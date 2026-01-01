use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::fs;
use std::process::Command;
use std::ptr;

#[cfg(unix)]
const RTLD_LAZY: c_int = 1;

#[cfg(unix)]
#[cfg_attr(not(target_os = "macos"), link(name = "dl"))]
extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lp_lib_file_name: *const c_char) -> *mut c_void;
    fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
    fn FreeLibrary(h_lib_module: *mut c_void) -> c_int;
}

unsafe fn dyn_open(c_name: *const c_char) -> *mut c_void {
    #[cfg(unix)]
    {
        dlopen(c_name, RTLD_LAZY)
    }
    #[cfg(windows)]
    {
        LoadLibraryA(c_name)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = c_name;
        ptr::null_mut()
    }
}

unsafe fn dyn_sym(handle: *mut c_void, c_sym: *const c_char) -> *mut c_void {
    #[cfg(unix)]
    {
        dlsym(handle, c_sym)
    }
    #[cfg(windows)]
    {
        GetProcAddress(handle, c_sym)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (handle, c_sym);
        ptr::null_mut()
    }
}

unsafe fn dyn_close(handle: *mut c_void) {
    #[cfg(unix)]
    {
        let _ = dlclose(handle);
    }
    #[cfg(windows)]
    {
        let _ = FreeLibrary(handle);
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = handle;
    }
}

const CUDA_DRIVER_LIB: &str = if cfg!(windows) { "nvcuda.dll" } else { "libcuda.so.1" };
const CUDA_NVRTC_LIB: &str = if cfg!(windows) { "nvrtc64_120_0.dll" } else { "libnvrtc.so" };

pub type CUresult = c_int;
pub type CUdevice = c_int;
pub type CUcontext = *mut c_void;
pub type CUmodule = *mut c_void;
pub type CUfunction = *mut c_void;
pub type CUstream = *mut c_void;
pub type CUdeviceptr = u64;

const CUDA_SUCCESS: CUresult = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GpuBackend {
    CudaReady {
        has_libcuda: bool,
        has_nvrtc: bool,
    },
    CpuFallback,
}

impl GpuBackend {
    pub fn detect() -> Self {
        let has_libcuda = probe_so(CUDA_DRIVER_LIB);
        let has_nvrtc = probe_so(CUDA_NVRTC_LIB);
        if has_libcuda {
            GpuBackend::CudaReady {
                has_libcuda,
                has_nvrtc,
            }
        } else {
            GpuBackend::CpuFallback
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            GpuBackend::CudaReady { .. } => "CUDA Driver API (RTX 4050 ready)",
            GpuBackend::CpuFallback => "CPU Fallback (Bare-Metal)",
        }
    }
}

fn probe_so(name: &str) -> bool {
    let Ok(c_name) = CString::new(name) else {
        return false;
    };
    unsafe {
        let handle = dyn_open(c_name.as_ptr());
        if handle.is_null() {
            false
        } else {
            dyn_close(handle);
            true
        }
    }
}

/// Embedded CUDA C kernels compiled via `nvcc --ptx` into `/tmp/gimel_tri_kernels.ptx`.
pub const CUDA_KERNELS_SRC: &str = r#"
#include <stdint.h>

extern "C" __global__ void kjv_ternary_dot_kernel(
    const unsigned long long* __restrict__ p1,
    const unsigned long long* __restrict__ n1,
    const unsigned long long* __restrict__ p2,
    const unsigned long long* __restrict__ n2,
    long long* __restrict__ out,
    int words)
{
    int idx = blockIdx.x * blockDim.x + threadIdx.x;
    long long diff = 0;
    if (idx < words) {
        unsigned long long a_p = p1[idx], a_n = n1[idx];
        unsigned long long b_p = p2[idx], b_n = n2[idx];
        int same = __popcll((a_p & b_p) | (a_n & b_n));
        int opp  = __popcll((a_p & b_n) | (a_n & b_p));
        diff = (long long)(same - opp);
    }
    if (diff != 0) {
        atomicAdd((unsigned long long*)out, (unsigned long long)diff);
    }
}

// Exact 9-byte TriTri layout: 9 x int8_t (T,W,L x K,J,V)
struct __align__(1) TriTri {
    int8_t tk, tj, tv;
    int8_t wk, wj, wv;
    int8_t lk, lj, lv;
};

__device__ __forceinline__ int8_t trit_act(int x) {
    return (int8_t)((x > 0) - (x < 0));
}

__device__ __forceinline__ int8_t quant_trit(int16_t x) {
    if (x > 12) return 1;
    if (x < -12) return -1;
    return 0;
}

extern "C" __global__ void tri_tri_batch_step_kernel(
    TriTri* __restrict__ tris,          // [batch_size * n_tris]
    int16_t* __restrict__ accs,         // [batch_size * n_tris * 9]
    int8_t* __restrict__ states,        // [batch_size * n_tris]
    int8_t* __restrict__ next_states,   // [batch_size * n_tris]
    float* __restrict__ readout_w,      // [batch_size * vocab_size * n_tris]
    float* __restrict__ readout_b,      // [batch_size * vocab_size]
    const int* __restrict__ row_ptr,    // [n_tris + 1]
    const int* __restrict__ col_idx,    // [n_edges]
    const int* __restrict__ boundary,   // [blen]
    const uint8_t* __restrict__ stream, // [stream_len]
    float* __restrict__ out_losses,     // [batch_size]
    int batch_size,
    int n_tris,
    int blen,
    int vocab_size,
    int stream_len,
    int steps)
{
    int b = blockIdx.x * blockDim.x + threadIdx.x;
    if (b >= batch_size) return;

    TriTri* my_tris = tris + (size_t)b * n_tris;
    int16_t* my_accs = accs + (size_t)b * n_tris * 9;
    int8_t* my_state = states + (size_t)b * n_tris;
    int8_t* my_next = next_states + (size_t)b * n_tris;
    float* my_rw = readout_w + (size_t)b * vocab_size * n_tris;
    float* my_rb = readout_b + (size_t)b * vocab_size;

    int start_off = (b * 17) % (stream_len - steps - 1);
    float total_loss = 0.0f;
    const float lr = 0.08f;

    float logits[256];

    for (int s = 0; s < steps; ++s) {
        uint8_t cur_byte = stream[start_off + s];
        uint8_t tgt_byte = stream[start_off + s + 1];

        // 1. Ternary message passing over CSR graph (matching GeoNet::step)
        for (int i = 0; i < n_tris; ++i) {
            int ext = 0;
            for (int bit = 0; bit < 8; ++bit) {
                if (boundary[bit % blen] == i) {
                    ext += (((cur_byte >> bit) & 1) ? 1 : -1) * 2;
                }
            }
            int msg = 0;
            int r0 = row_ptr[i];
            int r1 = row_ptr[i + 1];
            for (int e = r0; e < r1; ++e) {
                msg += (int)my_state[col_idx[e]];
            }
            int s_u = (int)my_state[i];
            TriTri tri = my_tris[i];
            int t_out = trit_act((int)tri.tk * s_u + (int)tri.tj * msg + (int)tri.tv * ext);
            int w_out = trit_act((int)tri.wk * msg + (int)tri.wj * ext + (int)tri.wv * t_out);
            int l_out = trit_act((int)tri.lk * ext + (int)tri.lj * t_out + (int)tri.lv * w_out);
            my_next[i] = trit_act(s_u + t_out + w_out + l_out);
        }
        float norm_sq = 0.0f;
        for (int i = 0; i < n_tris; ++i) {
            int8_t st = my_next[i];
            my_state[i] = st;
            norm_sq += (float)(st * st);
        }
        float inv_norm = (norm_sq > 0.0f) ? rsqrtf(norm_sq) : 0.0f;

        // 2. Readout logits over vocab_size & softmax cross-entropy loss
        float max_logit = -1e30f;
        for (int v = 0; v < vocab_size; ++v) {
            float sum = my_rb[v];
            float* rw_v = my_rw + (size_t)v * n_tris;
            for (int i = 0; i < n_tris; ++i) {
                sum += rw_v[i] * ((float)my_state[i] * inv_norm);
            }
            logits[v] = sum;
            if (sum > max_logit) {
                max_logit = sum;
            }
        }

        float sum_exp = 0.0f;
        for (int v = 0; v < vocab_size; ++v) {
            float e = expf(logits[v] - max_logit);
            logits[v] = e;
            sum_exp += e;
        }
        float inv_sum = 1.0f / sum_exp;
        float prob_tgt = logits[tgt_byte] * inv_sum;
        total_loss += -logf(fmaxf(prob_tgt, 1e-12f));

        // 3. Online softmax gradient update on float shadow-accumulator readout
        for (int v = 0; v < vocab_size; ++v) {
            float prob = logits[v] * inv_sum;
            float target = (v == (int)tgt_byte) ? 1.0f : 0.0f;
            float g = prob - target;
            my_rb[v] -= lr * g;
            float* rw_v = my_rw + (size_t)v * n_tris;
            for (int i = 0; i < n_tris; ++i) {
                float feat_i = (float)my_state[i] * inv_norm;
                rw_v[i] -= lr * g * feat_i;
            }
        }

        // 4. Online STE ternary weight update
        for (int i = 0; i < n_tris; ++i) {
            int8_t st = my_state[i];
            if (st != 0) {
                int base = i * 9;
                int16_t delta = (int16_t)st;
                my_accs[base + 6] += delta;
                my_accs[base + 7] += delta;
                my_accs[base + 8] += delta;
                my_tris[i].lk = quant_trit(my_accs[base + 6]);
                my_tris[i].lj = quant_trit(my_accs[base + 7]);
                my_tris[i].lv = quant_trit(my_accs[base + 8]);
            }
        }
    }

    out_losses[b] = total_loss / (float)steps;
}

extern "C" __global__ void let_tri_warp_step_kernel(
    TriTri* __restrict__ tris,          // [batch_size * n_tris]
    int16_t* __restrict__ accs,         // [batch_size * n_tris * 9]
    int8_t* __restrict__ states,        // [batch_size * n_tris]
    int8_t* __restrict__ next_states,   // [batch_size * n_tris]
    float* __restrict__ readout_w,      // [batch_size * vocab_size * n_tris]
    float* __restrict__ readout_b,      // [batch_size * vocab_size]
    float* __restrict__ bigram_b,       // [batch_size * vocab_size * vocab_size]
    const int* __restrict__ row_ptr,    // [n_tris + 1]
    const int* __restrict__ col_idx,    // [n_edges]
    const int* __restrict__ boundary,   // [blen]
    const uint8_t* __restrict__ stream, // [stream_len]
    float* __restrict__ out_losses,     // [batch_size]
    int batch_size,
    int n_tris,
    int blen,
    int vocab_size,
    int stream_len,
    int steps,
    int step_offset)
{
    int b = blockIdx.x;
    if (b >= batch_size) return;
    int tid = threadIdx.x;

    __shared__ float sh_logits[256];
    __shared__ float sh_probs[256];
    __shared__ float sh_reduce[128];

    TriTri* my_tris = tris + (size_t)b * n_tris;
    int16_t* my_accs = accs + (size_t)b * n_tris * 9;
    int8_t* my_state = states + (size_t)b * n_tris;
    int8_t* my_next = next_states + (size_t)b * n_tris;
    float* my_rw = readout_w + (size_t)b * vocab_size * n_tris;
    float* my_rb = readout_b + (size_t)b * vocab_size;
    float* my_bi = bigram_b + (size_t)b * vocab_size * vocab_size;

    float total_loss = 0.0f;
    float inv_norm = rsqrtf((float)n_tris);
    float lr = 0.045f;
    float lr_bi = 0.14f;

    for (int s = 0; s < steps; ++s) {
        size_t pos = ((size_t)b * 64 + (size_t)step_offset + (size_t)s) % (size_t)(stream_len - 1);
        uint8_t cur_byte = stream[pos];
        uint8_t tgt_byte = stream[pos + 1];

        // 1. Parallel GeoNet message passing
        for (int i = tid; i < n_tris; i += blockDim.x) {
            int ext_sum = 0;
            for (int k = 0; k < blen; ++k) {
                if (boundary[k] == i) {
                    ext_sum += ((cur_byte >> (k & 7)) & 1) ? 1 : -1;
                }
            }
            int nbr_sum = 0;
            int e_start = row_ptr[i];
            int e_end = row_ptr[i + 1];
            for (int e = e_start; e < e_end; ++e) {
                nbr_sum += (int)my_state[col_idx[e]];
            }
            TriTri tri = my_tris[i];
            int8_t k_act = trit_act((int)tri.tk * (int)my_state[i] + (int)tri.tj * nbr_sum + (int)tri.tv * ext_sum);
            int8_t w_act = trit_act((int)tri.wk * (int)k_act + (int)tri.wj * (int)my_state[i] + (int)tri.wv * nbr_sum);
            int8_t l_act = trit_act((int)tri.lk * (int)w_act + (int)tri.lj * (int)k_act + (int)tri.lv * ext_sum);
            my_next[i] = l_act;
        }
        __syncthreads();

        for (int i = tid; i < n_tris; i += blockDim.x) {
            my_state[i] = my_next[i];
        }
        __syncthreads();

        // 2. Parallel readout logits (2 classes per thread for vocab=256)
        for (int c = tid; c < vocab_size; c += blockDim.x) {
            float sum = my_rb[c] + my_bi[(size_t)cur_byte * vocab_size + c];
            const float* rw_c = my_rw + (size_t)c * n_tris;
            for (int i = 0; i < n_tris; ++i) {
                sum += rw_c[i] * ((float)my_state[i] * inv_norm);
            }
            sh_logits[c] = sum;
        }
        __syncthreads();

        // 3. Parallel max_logit reduction
        float local_max = -1e30f;
        for (int c = tid; c < vocab_size; c += blockDim.x) {
            if (sh_logits[c] > local_max) local_max = sh_logits[c];
        }
        sh_reduce[tid] = local_max;
        __syncthreads();
        for (int stride = blockDim.x >> 1; stride > 0; stride >>= 1) {
            if (tid < stride) {
                if (sh_reduce[tid + stride] > sh_reduce[tid]) {
                    sh_reduce[tid] = sh_reduce[tid + stride];
                }
            }
            __syncthreads();
        }
        float max_l = sh_reduce[0];

        // 4. Parallel exp & sum_exp reduction
        float local_sum = 0.0f;
        for (int c = tid; c < vocab_size; c += blockDim.x) {
            float ev = expf(sh_logits[c] - max_l);
            sh_probs[c] = ev;
            local_sum += ev;
        }
        sh_reduce[tid] = local_sum;
        __syncthreads();
        for (int stride = blockDim.x >> 1; stride > 0; stride >>= 1) {
            if (tid < stride) {
                sh_reduce[tid] += sh_reduce[tid + stride];
            }
            __syncthreads();
        }
        float inv_sum = 1.0f / fmaxf(sh_reduce[0], 1e-12f);

        for (int c = tid; c < vocab_size; c += blockDim.x) {
            sh_probs[c] *= inv_sum;
        }
        __syncthreads();

        if (tid == 0) {
            float p_tgt = fmaxf(sh_probs[tgt_byte], 1e-9f);
            total_loss += -logf(p_tgt);
        }

        // 5. Parallel readout + bigram SGD update
        for (int c = tid; c < vocab_size; c += blockDim.x) {
            float g = sh_probs[c] - (c == (int)tgt_byte ? 1.0f : 0.0f);
            my_rb[c] -= lr * g;
            my_bi[(size_t)cur_byte * vocab_size + c] -= lr_bi * g;
            float* rw_c = my_rw + (size_t)c * n_tris;
            for (int i = 0; i < n_tris; ++i) {
                rw_c[i] -= lr * g * ((float)my_state[i] * inv_norm);
            }
        }
        __syncthreads();

        // 6. Parallel STE update on TriTri
        int tgt_sgn = (tgt_byte & 1) ? 1 : -1;
        for (int i = tid; i < n_tris; i += blockDim.x) {
            int err_sgn = (my_state[i] == tgt_sgn) ? 1 : -1;
            int base = i * 9;
            for (int j = 0; j < 9; ++j) {
                int16_t v = my_accs[base + j] + (int16_t)err_sgn;
                if (v > 60) v = 60;
                if (v < -60) v = -60;
                my_accs[base + j] = v;
            }
            my_tris[i].tk = quant_trit(my_accs[base + 0]);
            my_tris[i].tj = quant_trit(my_accs[base + 1]);
            my_tris[i].tv = quant_trit(my_accs[base + 2]);
            my_tris[i].wk = quant_trit(my_accs[base + 3]);
            my_tris[i].wj = quant_trit(my_accs[base + 4]);
            my_tris[i].wv = quant_trit(my_accs[base + 5]);
            my_tris[i].lk = quant_trit(my_accs[base + 6]);
            my_tris[i].lj = quant_trit(my_accs[base + 7]);
            my_tris[i].lv = quant_trit(my_accs[base + 8]);
        }
        __syncthreads();
    }
    if (tid == 0) {
        out_losses[b] = total_loss / (float)steps;
    }
}

extern "C" __global__ void range_gated_kjv_dot_kernel(
    const unsigned long long* __restrict__ w_pos,
    const unsigned long long* __restrict__ w_neg,
    const unsigned long long* __restrict__ x_pos,
    const unsigned long long* __restrict__ x_neg,
    const int* __restrict__ lo,
    const int* __restrict__ hi,
    int* __restrict__ gated_out,
    unsigned char* __restrict__ active_mask,
    int num_rows,
    int words_per_row)
{
    int r = blockIdx.x;
    if (r >= num_rows) return;
    int lane = threadIdx.x & 31;
    const unsigned long long* wp = w_pos + (size_t)r * words_per_row;
    const unsigned long long* wn = w_neg + (size_t)r * words_per_row;
    int local_dot = 0;
    for (int w = lane; w < words_per_row; w += 32) {
        unsigned long long a_p = wp[w], a_n = wn[w];
        unsigned long long b_p = x_pos[w], b_n = x_neg[w];
        int same = __popcll((a_p & b_p) | (a_n & b_n));
        int opp  = __popcll((a_p & b_n) | (a_n & b_p));
        local_dot += (same - opp);
    }
    for (int offset = 16; offset > 0; offset >>= 1) {
        local_dot += __shfl_down_sync(0xffffffff, local_dot, offset);
    }
    if (lane == 0) {
        int l = lo[r];
        int h = hi[r];
        int active = (local_dot >= l && local_dot <= h) ? 1 : 0;
        gated_out[r] = active ? local_dot : 0;
        active_mask[r] = (unsigned char)active;
    }
}
"#;

struct CudaApi {
    _lib: *mut c_void,
    cu_init: unsafe extern "C" fn(c_uint) -> CUresult,
    cu_device_get: unsafe extern "C" fn(*mut CUdevice, c_int) -> CUresult,
    cu_device_get_name: unsafe extern "C" fn(*mut c_char, c_int, CUdevice) -> CUresult,
    cu_ctx_create: unsafe extern "C" fn(*mut CUcontext, c_uint, CUdevice) -> CUresult,
    cu_ctx_destroy: unsafe extern "C" fn(CUcontext) -> CUresult,
    cu_ctx_synchronize: unsafe extern "C" fn() -> CUresult,
    cu_module_load_data: unsafe extern "C" fn(*mut CUmodule, *const c_void) -> CUresult,
    cu_module_get_function:
        unsafe extern "C" fn(*mut CUfunction, CUmodule, *const c_char) -> CUresult,
    cu_mem_alloc: unsafe extern "C" fn(*mut CUdeviceptr, usize) -> CUresult,
    cu_mem_free: unsafe extern "C" fn(CUdeviceptr) -> CUresult,
    cu_memcpy_htod: unsafe extern "C" fn(CUdeviceptr, *const c_void, usize) -> CUresult,
    cu_memcpy_dtoh: unsafe extern "C" fn(*mut c_void, CUdeviceptr, usize) -> CUresult,
    cu_launch_kernel: unsafe extern "C" fn(
        CUfunction,
        c_uint,
        c_uint,
        c_uint,
        c_uint,
        c_uint,
        c_uint,
        c_uint,
        CUstream,
        *mut *mut c_void,
        *mut *mut c_void,
    ) -> CUresult,
}

unsafe fn load_sym<T>(lib: *mut c_void, name: &str) -> Result<T, String> {
    let c_name = CString::new(name).map_err(|e| e.to_string())?;
    let sym = dyn_sym(lib, c_name.as_ptr());
    if sym.is_null() {
        return Err(format!("symbol lookup failed for {name}"));
    }
    Ok(std::mem::transmute_copy(&sym))
}

impl CudaApi {
    fn load() -> Result<Self, String> {
        let lib_name = CString::new(CUDA_DRIVER_LIB).unwrap();
        let lib = unsafe { dyn_open(lib_name.as_ptr()) };
        if lib.is_null() {
            return Err(format!("dynamic load of {CUDA_DRIVER_LIB} failed"));
        }
        unsafe {
            Ok(Self {
                _lib: lib,
                cu_init: load_sym(lib, "cuInit")?,
                cu_device_get: load_sym(lib, "cuDeviceGet")?,
                cu_device_get_name: load_sym(lib, "cuDeviceGetName")?,
                cu_ctx_create: load_sym(lib, "cuCtxCreate_v2")?,
                cu_ctx_destroy: load_sym(lib, "cuCtxDestroy_v2")?,
                cu_ctx_synchronize: load_sym(lib, "cuCtxSynchronize")?,
                cu_module_load_data: load_sym(lib, "cuModuleLoadData")?,
                cu_module_get_function: load_sym(lib, "cuModuleGetFunction")?,
                cu_mem_alloc: load_sym(lib, "cuMemAlloc_v2")?,
                cu_mem_free: load_sym(lib, "cuMemFree_v2")?,
                cu_memcpy_htod: load_sym(lib, "cuMemcpyHtoD_v2")?,
                cu_memcpy_dtoh: load_sym(lib, "cuMemcpyDtoH_v2")?,
                cu_launch_kernel: load_sym(lib, "cuLaunchKernel")?,
            })
        }
    }
}

fn check_cu(res: CUresult, op: &str) -> Result<(), String> {
    if res == CUDA_SUCCESS {
        Ok(())
    } else {
        Err(format!("{op} failed with CUresult={res}"))
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn compile_ptx() -> Result<Vec<u8>, String> {
    let hash = fnv1a_64(CUDA_KERNELS_SRC.as_bytes());
    let tdir = std::env::temp_dir();
    let cu_path = tdir.join(format!("gimel_tri_{hash:016x}.cu"));
    let ptx_path = tdir.join(format!("gimel_tri_{hash:016x}.ptx"));
    if let Ok(mut cached) = fs::read(&ptx_path) {
        if !cached.is_empty() {
            cached.push(0);
            return Ok(cached);
        }
    }
    fs::write(&cu_path, CUDA_KERNELS_SRC)
        .map_err(|e| format!("write {}: {e}", cu_path.display()))?;

    let mut ok = false;
    for arch in ["sm_89", "sm_80", "sm_75", "sm_70"] {
        let status = Command::new("nvcc")
            .arg("--ptx")
            .arg(format!("-arch={arch}"))
            .arg(&cu_path)
            .arg("-o")
            .arg(&ptx_path)
            .status();
        if let Ok(s) = status {
            if s.success() {
                ok = true;
                break;
            }
        }
    }
    if !ok {
        return Err("nvcc --ptx failed for sm_89..sm_70".to_string());
    }
    let mut ptx = fs::read(&ptx_path)
        .map_err(|e| format!("read {}: {e}", ptx_path.display()))?;
    ptx.push(0); // null-terminated for cuModuleLoadData
    Ok(ptx)
}

#[derive(Default)]
struct CudaScratchArena {
    slots: [(CUdeviceptr, usize); 12],
}

pub struct CudaEngine {
    api: CudaApi,
    ctx: CUcontext,
    _module: CUmodule,
    fn_dot: CUfunction,
    fn_tri_batch: CUfunction,
    fn_let_warp: CUfunction,
    fn_range_gated_kjv: CUfunction,
    arena: std::sync::Mutex<CudaScratchArena>,
    pub device_name: String,
}

impl CudaEngine {
    pub fn new() -> Result<Self, String> {
        let api = CudaApi::load()?;
        unsafe {
            check_cu((api.cu_init)(0), "cuInit")?;
            let mut dev: CUdevice = 0;
            check_cu((api.cu_device_get)(&mut dev, 0), "cuDeviceGet")?;
            let mut name_buf = [0 as c_char; 256];
            check_cu(
                (api.cu_device_get_name)(name_buf.as_mut_ptr(), 256, dev),
                "cuDeviceGetName",
            )?;
            let device_name = CStr::from_ptr(name_buf.as_ptr())
                .to_string_lossy()
                .into_owned();

            let mut ctx: CUcontext = ptr::null_mut();
            check_cu((api.cu_ctx_create)(&mut ctx, 0, dev), "cuCtxCreate_v2")?;

            let ptx = compile_ptx()?;
            let mut module: CUmodule = ptr::null_mut();
            check_cu(
                (api.cu_module_load_data)(&mut module, ptx.as_ptr() as *const c_void),
                "cuModuleLoadData",
            )?;

            let mut fn_dot: CUfunction = ptr::null_mut();
            let dot_name = CString::new("kjv_ternary_dot_kernel").unwrap();
            check_cu(
                (api.cu_module_get_function)(&mut fn_dot, module, dot_name.as_ptr()),
                "cuModuleGetFunction(kjv_ternary_dot_kernel)",
            )?;

            let mut fn_tri_batch: CUfunction = ptr::null_mut();
            let tri_name = CString::new("tri_tri_batch_step_kernel").unwrap();
            check_cu(
                (api.cu_module_get_function)(&mut fn_tri_batch, module, tri_name.as_ptr()),
                "cuModuleGetFunction(tri_tri_batch_step_kernel)",
            )?;

            let mut fn_let_warp: CUfunction = ptr::null_mut();
            let let_name = CString::new("let_tri_warp_step_kernel").unwrap();
            check_cu(
                (api.cu_module_get_function)(&mut fn_let_warp, module, let_name.as_ptr()),
                "cuModuleGetFunction(let_tri_warp_step_kernel)",
            )?;

            let mut fn_range_gated_kjv: CUfunction = ptr::null_mut();
            let rg_name = CString::new("range_gated_kjv_dot_kernel").unwrap();
            check_cu(
                (api.cu_module_get_function)(&mut fn_range_gated_kjv, module, rg_name.as_ptr()),
                "cuModuleGetFunction(range_gated_kjv_dot_kernel)",
            )?;

            Ok(Self {
                api,
                ctx,
                _module: module,
                fn_dot,
                fn_tri_batch,
                fn_let_warp,
                fn_range_gated_kjv,
                arena: std::sync::Mutex::new(CudaScratchArena::default()),
                device_name,
            })
        }
    }

    pub fn alloc(&self, bytes: usize) -> Result<CUdeviceptr, String> {
        let mut dptr: CUdeviceptr = 0;
        unsafe {
            check_cu((self.api.cu_mem_alloc)(&mut dptr, bytes.max(4)), "cuMemAlloc_v2")?;
        }
        Ok(dptr)
    }

    pub fn free(&self, dptr: CUdeviceptr) {
        if dptr != 0 {
            unsafe {
                let _ = (self.api.cu_mem_free)(dptr);
            }
        }
    }

    fn ensure_arena_slot(
        &self,
        arena: &mut CudaScratchArena,
        slot_idx: usize,
        bytes: usize,
    ) -> Result<CUdeviceptr, String> {
        let (ptr, cap) = arena.slots[slot_idx];
        if cap >= bytes && ptr != 0 {
            return Ok(ptr);
        }
        if ptr != 0 {
            unsafe {
                let _ = (self.api.cu_mem_free)(ptr);
            }
        }
        let new_cap = bytes.max(4096);
        let new_ptr = self.alloc(new_cap)?;
        arena.slots[slot_idx] = (new_ptr, new_cap);
        Ok(new_ptr)
    }

    pub fn htod<T>(&self, dst: CUdeviceptr, src: &[T]) -> Result<(), String> {
        let bytes = std::mem::size_of_val(src);
        unsafe {
            check_cu(
                (self.api.cu_memcpy_htod)(dst, src.as_ptr() as *const c_void, bytes),
                "cuMemcpyHtoD_v2",
            )
        }
    }

    pub fn dtoh<T>(&self, dst: &mut [T], src: CUdeviceptr) -> Result<(), String> {
        let bytes = std::mem::size_of_val(dst);
        unsafe {
            check_cu(
                (self.api.cu_memcpy_dtoh)(dst.as_mut_ptr() as *mut c_void, src, bytes),
                "cuMemcpyDtoH_v2",
            )
        }
    }

    pub fn sync(&self) -> Result<(), String> {
        unsafe { check_cu((self.api.cu_ctx_synchronize)(), "cuCtxSynchronize") }
    }

    pub fn kjv_ternary_dot(&self, p1: &[u64], n1: &[u64], p2: &[u64], n2: &[u64]) -> Result<i64, String> {
        let words = p1.len().min(n1.len()).min(p2.len()).min(n2.len());
        if words == 0 {
            return Ok(0);
        }
        let bytes = words * std::mem::size_of::<u64>();
        let mut arena = self
            .arena
            .lock()
            .map_err(|_| "arena mutex poisoned".to_string())?;
        let d_p1 = self.ensure_arena_slot(&mut arena, 0, bytes)?;
        let d_n1 = self.ensure_arena_slot(&mut arena, 1, bytes)?;
        let d_p2 = self.ensure_arena_slot(&mut arena, 2, bytes)?;
        let d_n2 = self.ensure_arena_slot(&mut arena, 3, bytes)?;
        let d_out = self.ensure_arena_slot(&mut arena, 4, std::mem::size_of::<i64>())?;

        self.htod(d_p1, &p1[..words])?;
        self.htod(d_n1, &n1[..words])?;
        self.htod(d_p2, &p2[..words])?;
        self.htod(d_n2, &n2[..words])?;
        let zero = [0i64];
        self.htod(d_out, &zero)?;

        let mut words_i32 = words as c_int;
        let mut d_p1_arg = d_p1;
        let mut d_n1_arg = d_n1;
        let mut d_p2_arg = d_p2;
        let mut d_n2_arg = d_n2;
        let mut d_out_arg = d_out;

        let mut params: [*mut c_void; 6] = [
            &mut d_p1_arg as *mut _ as *mut c_void,
            &mut d_n1_arg as *mut _ as *mut c_void,
            &mut d_p2_arg as *mut _ as *mut c_void,
            &mut d_n2_arg as *mut _ as *mut c_void,
            &mut d_out_arg as *mut _ as *mut c_void,
            &mut words_i32 as *mut _ as *mut c_void,
        ];

        let block = 256u32;
        let grid = ((words as u32) + block - 1) / block;
        unsafe {
            check_cu(
                (self.api.cu_launch_kernel)(
                    self.fn_dot,
                    grid,
                    1,
                    1,
                    block,
                    1,
                    1,
                    0,
                    ptr::null_mut(),
                    params.as_mut_ptr(),
                    ptr::null_mut(),
                ),
                "cuLaunchKernel(kjv_ternary_dot_kernel)",
            )?;
        }
        self.sync()?;

        let mut out = [0i64];
        self.dtoh(&mut out, d_out)?;

        Ok(out[0])
    }

    #[allow(clippy::too_many_arguments)]
    pub fn launch_tri_batch(
        &self,
        d_tris: CUdeviceptr,
        d_accs: CUdeviceptr,
        d_states: CUdeviceptr,
        d_next_states: CUdeviceptr,
        d_readout_w: CUdeviceptr,
        d_readout_b: CUdeviceptr,
        d_row_ptr: CUdeviceptr,
        d_col_idx: CUdeviceptr,
        d_boundary: CUdeviceptr,
        d_stream: CUdeviceptr,
        d_out_losses: CUdeviceptr,
        batch_size: i32,
        n_tris: i32,
        blen: i32,
        vocab_size: i32,
        stream_len: i32,
        steps: i32,
    ) -> Result<(), String> {
        let mut a_tris = d_tris;
        let mut a_accs = d_accs;
        let mut a_states = d_states;
        let mut a_next = d_next_states;
        let mut a_rw = d_readout_w;
        let mut a_rb = d_readout_b;
        let mut a_rp = d_row_ptr;
        let mut a_ci = d_col_idx;
        let mut a_bnd = d_boundary;
        let mut a_str = d_stream;
        let mut a_out = d_out_losses;
        let mut a_bs = batch_size as c_int;
        let mut a_nt = n_tris as c_int;
        let mut a_bl = blen as c_int;
        let mut a_vs = vocab_size as c_int;
        let mut a_sl = stream_len as c_int;
        let mut a_st = steps as c_int;

        let mut params: [*mut c_void; 17] = [
            &mut a_tris as *mut _ as *mut c_void,
            &mut a_accs as *mut _ as *mut c_void,
            &mut a_states as *mut _ as *mut c_void,
            &mut a_next as *mut _ as *mut c_void,
            &mut a_rw as *mut _ as *mut c_void,
            &mut a_rb as *mut _ as *mut c_void,
            &mut a_rp as *mut _ as *mut c_void,
            &mut a_ci as *mut _ as *mut c_void,
            &mut a_bnd as *mut _ as *mut c_void,
            &mut a_str as *mut _ as *mut c_void,
            &mut a_out as *mut _ as *mut c_void,
            &mut a_bs as *mut _ as *mut c_void,
            &mut a_nt as *mut _ as *mut c_void,
            &mut a_bl as *mut _ as *mut c_void,
            &mut a_vs as *mut _ as *mut c_void,
            &mut a_sl as *mut _ as *mut c_void,
            &mut a_st as *mut _ as *mut c_void,
        ];

        let block = 128u32;
        let grid = ((batch_size as u32) + block - 1) / block;
        unsafe {
            check_cu(
                (self.api.cu_launch_kernel)(
                    self.fn_tri_batch,
                    grid,
                    1,
                    1,
                    block,
                    1,
                    1,
                    0,
                    ptr::null_mut(),
                    params.as_mut_ptr(),
                    ptr::null_mut(),
                ),
                "cuLaunchKernel(tri_tri_batch_step_kernel)",
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn launch_let_warp_batch(
        &self,
        d_tris: CUdeviceptr,
        d_accs: CUdeviceptr,
        d_states: CUdeviceptr,
        d_next_states: CUdeviceptr,
        d_readout_w: CUdeviceptr,
        d_readout_b: CUdeviceptr,
        d_bigram_b: CUdeviceptr,
        d_row_ptr: CUdeviceptr,
        d_col_idx: CUdeviceptr,
        d_boundary: CUdeviceptr,
        d_stream: CUdeviceptr,
        d_out_losses: CUdeviceptr,
        batch_size: i32,
        n_tris: i32,
        blen: i32,
        vocab_size: i32,
        stream_len: i32,
        steps: i32,
        step_offset: i32,
    ) -> Result<(), String> {
        let mut p_tris = d_tris;
        let mut p_accs = d_accs;
        let mut p_states = d_states;
        let mut p_next = d_next_states;
        let mut p_rw = d_readout_w;
        let mut p_rb = d_readout_b;
        let mut p_bi = d_bigram_b;
        let mut p_rp = d_row_ptr;
        let mut p_ci = d_col_idx;
        let mut p_bd = d_boundary;
        let mut p_st = d_stream;
        let mut p_out = d_out_losses;
        let mut p_bs = batch_size;
        let mut p_nt = n_tris;
        let mut p_bl = blen;
        let mut p_vs = vocab_size;
        let mut p_sl = stream_len;
        let mut p_sp = steps;
        let mut p_so = step_offset;

        let mut params: [*mut c_void; 19] = [
            &mut p_tris as *mut _ as *mut c_void,
            &mut p_accs as *mut _ as *mut c_void,
            &mut p_states as *mut _ as *mut c_void,
            &mut p_next as *mut _ as *mut c_void,
            &mut p_rw as *mut _ as *mut c_void,
            &mut p_rb as *mut _ as *mut c_void,
            &mut p_bi as *mut _ as *mut c_void,
            &mut p_rp as *mut _ as *mut c_void,
            &mut p_ci as *mut _ as *mut c_void,
            &mut p_bd as *mut _ as *mut c_void,
            &mut p_st as *mut _ as *mut c_void,
            &mut p_out as *mut _ as *mut c_void,
            &mut p_bs as *mut _ as *mut c_void,
            &mut p_nt as *mut _ as *mut c_void,
            &mut p_bl as *mut _ as *mut c_void,
            &mut p_vs as *mut _ as *mut c_void,
            &mut p_sl as *mut _ as *mut c_void,
            &mut p_sp as *mut _ as *mut c_void,
            &mut p_so as *mut _ as *mut c_void,
        ];

        let block = 128u32;
        let grid = batch_size as u32;
        unsafe {
            check_cu(
                (self.api.cu_launch_kernel)(
                    self.fn_let_warp,
                    grid,
                    1,
                    1,
                    block,
                    1,
                    1,
                    0,
                    ptr::null_mut(),
                    params.as_mut_ptr(),
                    ptr::null_mut(),
                ),
                "cuLaunchKernel(let_tri_warp_step_kernel)",
            )?;
        }
        Ok(())
    }
}

impl Drop for CudaEngine {
    fn drop(&mut self) {
        if let Ok(mut arena) = self.arena.lock() {
            for slot in arena.slots.iter_mut() {
                if slot.0 != 0 {
                    unsafe {
                        let _ = (self.api.cu_mem_free)(slot.0);
                    }
                    *slot = (0, 0);
                }
            }
        }
        if !self.ctx.is_null() {
            unsafe {
                let _ = (self.api.cu_ctx_destroy)(self.ctx);
            }
        }
    }
}

impl CudaEngine {
    pub fn range_gated_kjv_dot(
        &self,
        w_pos: &[u64],
        w_neg: &[u64],
        x_pos: &[u64],
        x_neg: &[u64],
        num_rows: usize,
        words_per_row: usize,
        lo: &[i32],
        hi: &[i32],
    ) -> Result<(Vec<i32>, Vec<u8>), String> {
        if num_rows == 0 {
            return Ok((Vec::new(), Vec::new()));
        }
        let w_len = num_rows
            .checked_mul(words_per_row)
            .ok_or_else(|| "num_rows * words_per_row overflow".to_string())?;
        if w_pos.len() < w_len || w_neg.len() < w_len {
            return Err("w_pos/w_neg slice too short for num_rows * words_per_row".to_string());
        }
        if x_pos.len() < words_per_row || x_neg.len() < words_per_row {
            return Err("x_pos/x_neg slice too short for words_per_row".to_string());
        }
        if lo.len() < num_rows || hi.len() < num_rows {
            return Err("lo/hi slice too short for num_rows".to_string());
        }

        let w_bytes = (w_len.max(1)) * std::mem::size_of::<u64>();
        let x_bytes = (words_per_row.max(1)) * std::mem::size_of::<u64>();
        let row_i32_bytes = num_rows * std::mem::size_of::<i32>();
        let row_u8_bytes = num_rows * std::mem::size_of::<u8>();

        let mut arena = self
            .arena
            .lock()
            .map_err(|_| "arena mutex poisoned".to_string())?;
        let d_w_pos = self.ensure_arena_slot(&mut arena, 0, w_bytes)?;
        let d_w_neg = self.ensure_arena_slot(&mut arena, 1, w_bytes)?;
        let d_x_pos = self.ensure_arena_slot(&mut arena, 2, x_bytes)?;
        let d_x_neg = self.ensure_arena_slot(&mut arena, 3, x_bytes)?;
        let d_lo = self.ensure_arena_slot(&mut arena, 4, row_i32_bytes)?;
        let d_hi = self.ensure_arena_slot(&mut arena, 5, row_i32_bytes)?;
        let d_out = self.ensure_arena_slot(&mut arena, 6, row_i32_bytes)?;
        let d_mask = self.ensure_arena_slot(&mut arena, 7, row_u8_bytes)?;

        let res = (|| -> Result<(Vec<i32>, Vec<u8>), String> {
            if w_len > 0 {
                self.htod(d_w_pos, &w_pos[..w_len])?;
                self.htod(d_w_neg, &w_neg[..w_len])?;
            }
            if words_per_row > 0 {
                self.htod(d_x_pos, &x_pos[..words_per_row])?;
                self.htod(d_x_neg, &x_neg[..words_per_row])?;
            }
            self.htod(d_lo, &lo[..num_rows])?;
            self.htod(d_hi, &hi[..num_rows])?;

            let mut d_w_pos_arg = d_w_pos;
            let mut d_w_neg_arg = d_w_neg;
            let mut d_x_pos_arg = d_x_pos;
            let mut d_x_neg_arg = d_x_neg;
            let mut d_lo_arg = d_lo;
            let mut d_hi_arg = d_hi;
            let mut d_out_arg = d_out;
            let mut d_mask_arg = d_mask;
            let mut num_rows_i32 = num_rows as c_int;
            let mut words_i32 = words_per_row as c_int;

            let mut params: [*mut c_void; 10] = [
                &mut d_w_pos_arg as *mut _ as *mut c_void,
                &mut d_w_neg_arg as *mut _ as *mut c_void,
                &mut d_x_pos_arg as *mut _ as *mut c_void,
                &mut d_x_neg_arg as *mut _ as *mut c_void,
                &mut d_lo_arg as *mut _ as *mut c_void,
                &mut d_hi_arg as *mut _ as *mut c_void,
                &mut d_out_arg as *mut _ as *mut c_void,
                &mut d_mask_arg as *mut _ as *mut c_void,
                &mut num_rows_i32 as *mut _ as *mut c_void,
                &mut words_i32 as *mut _ as *mut c_void,
            ];

            unsafe {
                check_cu(
                    (self.api.cu_launch_kernel)(
                        self.fn_range_gated_kjv,
                        num_rows as u32,
                        1,
                        1,
                        32,
                        1,
                        1,
                        0,
                        ptr::null_mut(),
                        params.as_mut_ptr(),
                        ptr::null_mut(),
                    ),
                    "cuLaunchKernel(range_gated_kjv_dot_kernel)",
                )?;
            }
            self.sync()?;

            let mut gated_out = vec![0i32; num_rows];
            let mut active_mask = vec![0u8; num_rows];
            self.dtoh(&mut gated_out, d_out)?;
            self.dtoh(&mut active_mask, d_mask)?;
            Ok((gated_out, active_mask))
        })();

        res
    }
}

pub fn range_gated_kjv_dot_cpu(
    w_pos: &[u64],
    w_neg: &[u64],
    x_pos: &[u64],
    x_neg: &[u64],
    num_rows: usize,
    words_per_row: usize,
    lo: &[i32],
    hi: &[i32],
) -> (Vec<i32>, Vec<u8>) {
    let mut gated_out = vec![0i32; num_rows];
    let mut active_mask = vec![0u8; num_rows];
    for r in 0..num_rows {
        let base = r * words_per_row;
        let mut dot = 0i32;
        for w in 0..words_per_row {
            let a_p = w_pos[base + w];
            let a_n = w_neg[base + w];
            let b_p = x_pos[w];
            let b_n = x_neg[w];
            let same = ((a_p & b_p) | (a_n & b_n)).count_ones() as i32;
            let opp = ((a_p & b_n) | (a_n & b_p)).count_ones() as i32;
            dot += same - opp;
        }
        if dot >= lo[r] && dot <= hi[r] {
            gated_out[r] = dot;
            active_mask[r] = 1;
        }
    }
    (gated_out, active_mask)
}

pub fn query_gpu_temp_c() -> Option<f32> {
    let out = Command::new("nvidia-smi")
        .args(["--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines().next()?.trim().parse::<f32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{KjvBitPlane, Trit};

    #[test]
    fn test_gpu_detect_no_panic() {
        let backend = GpuBackend::detect();
        assert!(!backend.label().is_empty());
        assert!(!CUDA_KERNELS_SRC.is_empty());
    }

    #[test]
    fn test_cuda_engine_and_kjv_dot_exact() {
        let engine = CudaEngine::new().expect("CudaEngine::new() must succeed on RTX 4050");
        assert!(!engine.device_name.is_empty());

        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next_trit = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            match seed % 3 {
                0 => Trit::Neg,
                1 => Trit::Zero,
                _ => Trit::Pos,
            }
        };

        let len = 4096;
        let v1: Vec<Trit> = (0..len).map(|_| next_trit()).collect();
        let v2: Vec<Trit> = (0..len).map(|_| next_trit()).collect();
        let bp1 = KjvBitPlane::from_trits(&v1);
        let bp2 = KjvBitPlane::from_trits(&v2);

        let cpu_dot = bp1.dot(&bp2);
        let gpu_dot = engine
            .kjv_ternary_dot(&bp1.pos, &bp1.neg, &bp2.pos, &bp2.neg)
            .expect("kjv_ternary_dot_kernel");
        assert_eq!(cpu_dot, gpu_dot, "CPU vs GPU KjvBitPlane::dot must be bit-for-bit exact");
    }

    #[test]
    fn test_range_gated_kjv_dot_gpu_cpu_exact_parity() {
        let Ok(engine) = CudaEngine::new() else {
            return;
        };

        let mut seed: u64 = 0xD1B5_4A32_D192_ED03;
        let mut next_trit = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            match seed % 3 {
                0 => Trit::Neg,
                1 => Trit::Zero,
                _ => Trit::Pos,
            }
        };

        for &(num_rows, words_per_row) in &[(1usize, 1usize), (17, 7), (64, 65)] {
            let n_trits = words_per_row * 64;
            let x_trits: Vec<Trit> = (0..n_trits).map(|_| next_trit()).collect();
            let x_bp = KjvBitPlane::from_trits(&x_trits);

            let mut w_pos = Vec::with_capacity(num_rows * words_per_row);
            let mut w_neg = Vec::with_capacity(num_rows * words_per_row);
            let mut lo = Vec::with_capacity(num_rows);
            let mut hi = Vec::with_capacity(num_rows);

            for r in 0..num_rows {
                let row_trits: Vec<Trit> = (0..n_trits).map(|_| next_trit()).collect();
                let row_bp = KjvBitPlane::from_trits(&row_trits);
                let raw_dot = row_bp.dot(&x_bp) as i32;
                w_pos.extend_from_slice(&row_bp.pos);
                w_neg.extend_from_slice(&row_bp.neg);

                match r % 5 {
                    0 => {
                        lo.push(raw_dot - 10);
                        hi.push(raw_dot + 10);
                    }
                    1 => {
                        lo.push(raw_dot);
                        hi.push(raw_dot);
                    }
                    2 => {
                        lo.push(raw_dot + 1);
                        hi.push(raw_dot + 20);
                    }
                    3 => {
                        lo.push(raw_dot - 20);
                        hi.push(raw_dot - 1);
                    }
                    _ => {
                        lo.push(i32::MIN / 2);
                        hi.push(i32::MAX / 2);
                    }
                }
            }

            let (cpu_gated, cpu_mask) = range_gated_kjv_dot_cpu(
                &w_pos,
                &w_neg,
                &x_bp.pos,
                &x_bp.neg,
                num_rows,
                words_per_row,
                &lo,
                &hi,
            );
            let (gpu_gated, gpu_mask) = engine
                .range_gated_kjv_dot(
                    &w_pos,
                    &w_neg,
                    &x_bp.pos,
                    &x_bp.neg,
                    num_rows,
                    words_per_row,
                    &lo,
                    &hi,
                )
                .expect("range_gated_kjv_dot_kernel");

            assert_eq!(
                gpu_gated, cpu_gated,
                "gated_out mismatch for rows={num_rows}, words={words_per_row}"
            );
            assert_eq!(
                gpu_mask, cpu_mask,
                "active_mask mismatch for rows={num_rows}, words={words_per_row}"
            );
        }
    }
}
