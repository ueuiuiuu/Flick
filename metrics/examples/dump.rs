//! Developer helper: sample twice and print what the UI will receive.
//!
//! `cargo run -p tm-metrics --example dump`

use tm_metrics::Sampler;

fn main() {
    let mut sampler = Sampler::new();
    let first = sampler.sample();
    std::thread::sleep(std::time::Duration::from_millis(1000));
    let snap = sampler.sample();

    println!(
        "CPU {:.1}%  {} cores @ {} MHz  mem {:.2}/{:.2} GB  commit {:.2}/{:.2} GB  uptime {}s",
        snap.cpu_percent,
        snap.logical_cores,
        snap.cpu_base_mhz,
        snap.memory_used as f64 / 1073741824.0,
        snap.memory_total as f64 / 1073741824.0,
        snap.commit_used as f64 / 1073741824.0,
        snap.commit_limit as f64 / 1073741824.0,
        snap.uptime_secs,
    );
    println!(
        "user {} (elevated={})  processes {} threads {} handles {}",
        snap.user_name, snap.elevated, snap.process_count, snap.thread_count, snap.handle_count
    );
    println!("services {}  startup {}", snap.services.len(), snap.startup.len());
    println!(
        "disk active {:.1}%  read {:.1} MB/s  write {:.1} MB/s  total {:.1} GB  free {:.1} GB",
        snap.disk_active_percent,
        snap.disk_read_bps / 1_048_576.0,
        snap.disk_write_bps / 1_048_576.0,
        snap.disk_total_bytes as f64 / 1_073_741_824.0,
        snap.disk_free_bytes as f64 / 1_073_741_824.0,
    );
    println!(
        "gpu available={} name={:?} util {:.1}%  dedicated {:.2}/{:.2} GB  shared {:.2} GB",
        snap.gpu_available,
        snap.gpu_name,
        snap.gpu_util_percent,
        snap.gpu_dedicated_used as f64 / 1_073_741_824.0,
        snap.gpu_dedicated_total as f64 / 1_073_741_824.0,
        snap.gpu_shared_used as f64 / 1_073_741_824.0,
    );
    println!(
        "net available={} wireless={} name={:?} util {:.1}%  recv {:.2} Mbps  send {:.2} Mbps  link {:.0} Mbps",
        snap.net_available,
        snap.net_wireless,
        snap.net_name,
        snap.net_util_percent,
        snap.net_recv_bps * 8.0 / 1_000_000.0,
        snap.net_send_bps * 8.0 / 1_000_000.0,
        snap.net_link_bps / 1_000_000.0,
    );
    println!();
    let mut procs: Vec<_> = snap.processes.iter().collect();
    procs.sort_by(|a, b| b.cpu_percent.total_cmp(&a.cpu_percent));
    for p in procs.iter().take(12) {
        println!(
            "{:>6}  {:>10}  {:>6.1}%  {:>8.1} MB  t{:>3} h{:>5}  {:>10}  {}  {}",
            p.pid,
            p.name,
            p.cpu_percent,
            p.memory as f64 / 1048576.0,
            p.threads,
            p.handles,
            p.user,
            p.status.label(),
            p.path
        );
    }
    println!();
    for s in snap.services.iter().take(6) {
        println!("service {:<40} {:>6?} running={} start={}", s.name, s.pid, s.running, s.start_type);
    }
    for s in snap.startup.iter().take(6) {
        println!("startup {:<30} [{}] {}", s.name, s.location, s.command);
    }
    println!("first sample cpu {:.1}% (delta baseline)", first.cpu_percent);
}
