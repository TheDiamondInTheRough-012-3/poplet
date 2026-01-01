//! Pillar 11 Bare-Metal Runtime: zero-dependency `std::thread` worker pool,
//! hybrid CPU/CUDA dispatch (`ComputeEngine`), and circadian `ThermalGuard`.

use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::core::trit_kjv::dot_trit_planes;
use crate::metal::cuda_metal::{query_gpu_temp_c, range_gated_kjv_dot_cpu, CudaEngine};

type Job = Box<dyn FnOnce() + Send + 'static>;

/// Zero-dependency `std::thread` worker pool using `Arc<Mutex<mpsc::Receiver<Job>>>`.
pub struct CpuWorkerPool {
    workers: Vec<JoinHandle<()>>,
    sender: Option<mpsc::Sender<Job>>,
}

impl CpuWorkerPool {
    pub fn new(num_threads: usize) -> Self {
        let count = num_threads.max(1);
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let mut workers = Vec::with_capacity(count);
        for _ in 0..count {
            let rx_clone = Arc::clone(&rx);
            let handle = thread::spawn(move || loop {
                let job = {
                    let guard = match rx_clone.lock() {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    guard.recv()
                };
                match job {
                    Ok(f) => f(),
                    Err(_) => break,
                }
            });
            workers.push(handle);
        }
        Self {
            workers,
            sender: Some(tx),
        }
    }

    pub fn num_threads(&self) -> usize {
        self.workers.len()
    }

    /// Maps `f` over `items` across the worker pool, preserving exact input order.
    pub fn parallel_map<T, R, F>(&self, items: Vec<T>, f: F) -> Vec<R>
    where
        T: Send + 'static,
        R: Send + 'static,
        F: Fn(T) -> R + Send + Sync + 'static,
    {
        let n = items.len();
        if n == 0 {
            return Vec::new();
        }
        if n == 1 || self.workers.len() <= 1 {
            return items.into_iter().map(f).collect();
        }

        let f = Arc::new(f);
        let (res_tx, res_rx) = mpsc::channel::<(usize, R)>();

        if let Some(ref tx) = self.sender {
            for (idx, item) in items.into_iter().enumerate() {
                let f_clone = Arc::clone(&f);
                let res_tx_clone = res_tx.clone();
                let _ = tx.send(Box::new(move || {
                    let out = f_clone(item);
                    let _ = res_tx_clone.send((idx, out));
                }));
            }
        }
        drop(res_tx);

        let mut slots: Vec<Option<R>> = (0..n).map(|_| None).collect();
        for (idx, val) in res_rx {
            if idx < n {
                slots[idx] = Some(val);
            }
        }
        slots.into_iter().flatten().collect()
    }
}

impl Drop for CpuWorkerPool {
    fn drop(&mut self) {
        drop(self.sender.take());
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ComputeMode {
    #[default]
    CpuFirst,
    CudaPreferred,
}

/// Hybrid CPU + optional CUDA compute runtime.
pub struct ComputeEngine {
    pool: CpuWorkerPool,
    mode: ComputeMode,
    cuda: Option<CudaEngine>,
}

impl std::fmt::Debug for ComputeEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComputeEngine")
            .field("mode", &self.mode)
            .field("has_cuda", &self.cuda.is_some())
            .field("num_threads", &self.pool.num_threads())
            .finish()
    }
}

/// Process-wide shared default `ComputeEngine` so instantiating multiple `LetCore`
/// instances across tests or benches does not spawn hundreds of OS worker threads.
pub fn shared_default_runtime() -> std::sync::Arc<ComputeEngine> {
    thread_local! {
        static SHARED_RT: std::sync::Arc<ComputeEngine> =
            std::sync::Arc::new(ComputeEngine::new(2, ComputeMode::CudaPreferred));
    }
    SHARED_RT.with(|rt| rt.clone())
}

impl ComputeEngine {
    pub fn new(num_threads: usize, mode: ComputeMode) -> Self {
        let cuda = match mode {
            ComputeMode::CudaPreferred => CudaEngine::new().ok(),
            ComputeMode::CpuFirst => None,
        };
        Self {
            pool: CpuWorkerPool::new(num_threads),
            mode,
            cuda,
        }
    }

    pub fn mode(&self) -> ComputeMode {
        self.mode
    }

    pub fn has_cuda(&self) -> bool {
        self.cuda.is_some()
    }

    pub fn pool(&self) -> &CpuWorkerPool {
        &self.pool
    }

    /// Ternary KJV dot product across bit-planes.
    /// Dispatches to CUDA when `CudaPreferred`, engine is available, and `!p1.is_empty()`.
    pub fn kjv_dot_planes(&self, p1: &[u64], n1: &[u64], p2: &[u64], n2: &[u64]) -> i64 {
        if self.mode == ComputeMode::CudaPreferred && !p1.is_empty() {
            if let Some(ref engine) = self.cuda {
                if let Ok(val) = engine.kjv_ternary_dot(p1, n1, p2, n2) {
                    return val;
                }
            }
        }
        dot_trit_planes(p1, n1, p2, n2)
    }

    /// Range-gated KJV dot product across `rows` rows of `words_per_row` `u64` words.
    #[allow(clippy::too_many_arguments)]
    pub fn range_gated_kjv_dot(
        &self,
        w_pos: &[u64],
        w_neg: &[u64],
        x_pos: &[u64],
        x_neg: &[u64],
        lo: &[f32],
        hi: &[f32],
        rows: usize,
        words_per_row: usize,
    ) -> (Vec<f32>, Vec<u8>) {
        if rows == 0 {
            return (Vec::new(), Vec::new());
        }

        let lo_i32: Vec<i32> = lo.iter().map(|&v| v as i32).collect();
        let hi_i32: Vec<i32> = hi.iter().map(|&v| v as i32).collect();

        if self.mode == ComputeMode::CudaPreferred {
            if let Some(ref engine) = self.cuda {
                if let Ok((dots, mask)) = engine.range_gated_kjv_dot(
                    w_pos,
                    w_neg,
                    x_pos,
                    x_neg,
                    rows,
                    words_per_row,
                    &lo_i32,
                    &hi_i32,
                ) {
                    let dots_f32 = dots.into_iter().map(|v| v as f32).collect();
                    return (dots_f32, mask);
                }
            }
        }

        if rows >= 32 && self.pool.num_threads() > 1 {
            let x_pos_arc = Arc::new(x_pos.to_vec());
            let x_neg_arc = Arc::new(x_neg.to_vec());
            let row_items: Vec<(Vec<u64>, Vec<u64>, i32, i32)> = (0..rows)
                .map(|r| {
                    let base = r * words_per_row;
                    let end = (base + words_per_row).min(w_pos.len()).min(w_neg.len());
                    let wp = if base < end {
                        w_pos[base..end].to_vec()
                    } else {
                        Vec::new()
                    };
                    let wn = if base < end {
                        w_neg[base..end].to_vec()
                    } else {
                        Vec::new()
                    };
                    let l = lo_i32.get(r).copied().unwrap_or(i32::MIN);
                    let h = hi_i32.get(r).copied().unwrap_or(i32::MAX);
                    (wp, wn, l, h)
                })
                .collect();

            let results = self.pool.parallel_map(row_items, move |(wp, wn, l, h)| {
                let len = wp.len().min(wn.len()).min(x_pos_arc.len()).min(x_neg_arc.len());
                let dot = dot_trit_planes(&wp[..len], &wn[..len], &x_pos_arc[..len], &x_neg_arc[..len])
                    as i32;
                if dot >= l && dot <= h {
                    (dot as f32, 1u8)
                } else {
                    (0.0f32, 0u8)
                }
            });

            let mut out_dots = Vec::with_capacity(rows);
            let mut out_mask = Vec::with_capacity(rows);
            for (d, m) in results {
                out_dots.push(d);
                out_mask.push(m);
            }
            return (out_dots, out_mask);
        }

        let (dots, mask) = range_gated_kjv_dot_cpu(
            w_pos,
            w_neg,
            x_pos,
            x_neg,
            rows,
            words_per_row,
            &lo_i32,
            &hi_i32,
        );
        (dots.into_iter().map(|v| v as f32).collect(), mask)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThermalDecision {
    Wake,
    DmnRemSleep,
    HardAbort,
}

/// Circadian thermal guard enforcing 2:1 Wake:DMN-REM duty cycle and 78C/85C thresholds.
#[derive(Debug, Clone, Default)]
pub struct ThermalGuard {
    pub wake_steps: u64,
    pub sleep_steps: u64,
    pub last_temp_c: Option<i32>,
}

impl ThermalGuard {
    pub const REM_TRIGGER_C: i32 = 78;
    pub const HARD_ABORT_C: i32 = 85;
    pub const WAKE_TO_SLEEP_RATIO: (u64, u64) = (2, 1);

    pub fn new() -> Self {
        Self::default()
    }

    pub fn decide(&mut self, temp_c: Option<i32>) -> ThermalDecision {
        self.last_temp_c = temp_c;
        if let Some(t) = temp_c {
            if t >= Self::HARD_ABORT_C {
                return ThermalDecision::HardAbort;
            }
            if t >= Self::REM_TRIGGER_C {
                self.sleep_steps += 1;
                return ThermalDecision::DmnRemSleep;
            }
        }
        if self.wake_steps >= 2 * (self.sleep_steps + 1) {
            self.sleep_steps += 1;
            ThermalDecision::DmnRemSleep
        } else {
            self.wake_steps += 1;
            ThermalDecision::Wake
        }
    }

    pub fn poll_live_temp_c() -> Option<i32> {
        query_gpu_temp_c().map(|t| t.round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cpu_worker_pool_parallel_map_order() {
        let pool = CpuWorkerPool::new(4);
        assert_eq!(pool.num_threads(), 4);
        let items: Vec<usize> = (0..100).collect();
        let out = pool.parallel_map(items, |x| x * x + 1);
        let expected: Vec<usize> = (0..100).map(|x| x * x + 1).collect();
        assert_eq!(out, expected);
    }

    #[test]
    fn test_compute_runtime_cpu_and_cuda_parity() {
        let cpu_rt = ComputeEngine::new(4, ComputeMode::CpuFirst);
        let p1: Vec<u64> = (0..128).map(|i| 0x5555_5555_5555_5555u64 ^ (i as u64)).collect();
        let n1: Vec<u64> = (0..128).map(|i| 0xAAAA_AAAA_AAAA_AAAAu64 ^ (i as u64)).collect();
        let p2: Vec<u64> = (0..128).map(|i| 0x3333_3333_3333_3333u64.wrapping_add(i as u64)).collect();
        let n2: Vec<u64> = (0..128).map(|i| 0xCCCC_CCCC_CCCC_CCCCu64.wrapping_add(i as u64)).collect();

        let cpu_dot = cpu_rt.kjv_dot_planes(&p1, &n1, &p2, &n2);
        assert_eq!(cpu_dot, dot_trit_planes(&p1, &n1, &p2, &n2));

        let rows = 40;
        let words_per_row = 2;
        let w_pos: Vec<u64> = (0..rows * words_per_row).map(|i| (i as u64) * 7 + 1).collect();
        let w_neg: Vec<u64> = (0..rows * words_per_row).map(|i| (i as u64) * 3 + 2).collect();
        let x_pos = vec![0x0F0F_0F0F_0F0F_0F0Fu64; words_per_row];
        let x_neg = vec![0xF0F0_F0F0_F0F0_F0F0u64; words_per_row];
        let lo = vec![-100.0f32; rows];
        let hi = vec![100.0f32; rows];

        let (cpu_dots, cpu_mask) =
            cpu_rt.range_gated_kjv_dot(&w_pos, &w_neg, &x_pos, &x_neg, &lo, &hi, rows, words_per_row);
        assert_eq!(cpu_dots.len(), rows);
        assert_eq!(cpu_mask.len(), rows);

        if CudaEngine::new().is_ok() {
            let cuda_rt = ComputeEngine::new(4, ComputeMode::CudaPreferred);
            assert!(cuda_rt.has_cuda());
            let cuda_dot = cuda_rt.kjv_dot_planes(&p1, &n1, &p2, &n2);
            assert_eq!(cuda_dot, cpu_dot);

            let (cuda_dots, cuda_mask) = cuda_rt.range_gated_kjv_dot(
                &w_pos,
                &w_neg,
                &x_pos,
                &x_neg,
                &lo,
                &hi,
                rows,
                words_per_row,
            );
            assert_eq!(cuda_dots, cpu_dots);
            assert_eq!(cuda_mask, cpu_mask);
        }
    }

    #[test]
    fn test_thermal_guard_78c_85c_and_2_to_1_duty() {
        let mut guard = ThermalGuard::new();
        assert_eq!(guard.decide(Some(50)), ThermalDecision::Wake);
        assert_eq!(guard.decide(Some(50)), ThermalDecision::Wake);
        // 2:1 Wake:DMN-REM duty cycle triggers sleep on 3rd step
        assert_eq!(guard.decide(Some(50)), ThermalDecision::DmnRemSleep);
        assert_eq!(guard.wake_steps, 2);
        assert_eq!(guard.sleep_steps, 1);

        // 78C triggers DMN-REM sleep immediately
        assert_eq!(guard.decide(Some(78)), ThermalDecision::DmnRemSleep);
        // 85C triggers HardAbort
        assert_eq!(guard.decide(Some(85)), ThermalDecision::HardAbort);
    }
}
