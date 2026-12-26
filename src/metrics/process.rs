//! The process collector of the Go client library.
//!
//! The one of the `prometheus` crate has other metrics: whole CPU seconds, a thread count that Go
//! does not have, and neither the memory limit nor the network counters.

use std::fs;

use prometheus::core::{Collector, Desc};
use prometheus::proto::MetricFamily;
use prometheus::{Counter, Gauge, Opts};

/// The unit of the times in `/proc`, which the Linux ABI fixes. The Go library uses it too.
const USER_HZ: f64 = 100.0;

#[derive(Clone, Copy)]
enum Kind {
    Counter,
    Gauge,
}

struct Metric {
    name: &'static str,
    help: &'static str,
    kind: Kind,
}

const fn metric(name: &'static str, help: &'static str, kind: Kind) -> Metric {
    Metric { name, help, kind }
}

const CPU_TOTAL: Metric = metric(
    "process_cpu_seconds_total",
    "Total user and system CPU time spent in seconds.",
    Kind::Counter,
);
const OPEN_FDS: Metric = metric(
    "process_open_fds",
    "Number of open file descriptors.",
    Kind::Gauge,
);
const MAX_FDS: Metric = metric(
    "process_max_fds",
    "Maximum number of open file descriptors.",
    Kind::Gauge,
);
const VSIZE: Metric = metric(
    "process_virtual_memory_bytes",
    "Virtual memory size in bytes.",
    Kind::Gauge,
);
const MAX_VSIZE: Metric = metric(
    "process_virtual_memory_max_bytes",
    "Maximum amount of virtual memory available in bytes.",
    Kind::Gauge,
);
const RSS: Metric = metric(
    "process_resident_memory_bytes",
    "Resident memory size in bytes.",
    Kind::Gauge,
);
const START_TIME: Metric = metric(
    "process_start_time_seconds",
    "Start time of the process since unix epoch in seconds.",
    Kind::Gauge,
);
const IN_BYTES: Metric = metric(
    "process_network_receive_bytes_total",
    "Number of bytes received by the process over the network.",
    Kind::Counter,
);
const OUT_BYTES: Metric = metric(
    "process_network_transmit_bytes_total",
    "Number of bytes sent by the process over the network.",
    Kind::Counter,
);

const ALL: [&Metric; 9] = [
    &CPU_TOTAL,
    &OPEN_FDS,
    &MAX_FDS,
    &VSIZE,
    &MAX_VSIZE,
    &RSS,
    &START_TIME,
    &IN_BYTES,
    &OUT_BYTES,
];

impl Metric {
    fn collector(&self, value: f64) -> Box<dyn Collector> {
        let opts = Opts::new(self.name, self.help);
        let valid = "the description of the metric is valid";
        match self.kind {
            Kind::Counter => {
                let counter = Counter::with_opts(opts).expect(valid);
                counter.inc_by(value.max(0.0));
                Box::new(counter)
            }
            Kind::Gauge => {
                let gauge = Gauge::with_opts(opts).expect(valid);
                gauge.set(value);
                Box::new(gauge)
            }
        }
    }
}

#[derive(Clone)]
pub struct ProcessCollector {
    descriptions: Vec<Desc>,
}

impl ProcessCollector {
    pub fn new() -> Self {
        let descriptions = ALL
            .iter()
            .flat_map(|metric| {
                let collector = metric.collector(0.0);
                collector.desc().into_iter().cloned().collect::<Vec<_>>()
            })
            .collect();
        ProcessCollector { descriptions }
    }
}

impl Collector for ProcessCollector {
    fn desc(&self) -> Vec<&Desc> {
        self.descriptions.iter().collect()
    }

    /// A value that cannot be read is left out, as in Go.
    fn collect(&self) -> Vec<MetricFamily> {
        let mut values: Vec<(&Metric, Option<f64>)> = Vec::new();

        if let Some(stat) = read("/proc/self/stat").as_deref().and_then(Stat::parse) {
            let boot_time = read("/proc/stat")
                .as_deref()
                .and_then(|text| number_after(text, "btime"));
            values.push((&CPU_TOTAL, Some(stat.cpu_ticks / USER_HZ)));
            values.push((&VSIZE, Some(stat.virtual_memory)));
            values.push((
                &START_TIME,
                boot_time.map(|boot_time| boot_time + stat.start_ticks / USER_HZ),
            ));
        }
        // The stat file counts in pages, whose size the standard library does not tell.
        let resident_kb = read("/proc/self/status")
            .as_deref()
            .and_then(|text| number_after(text, "VmRSS:"));
        values.push((&RSS, resident_kb.map(|kb| kb * 1024.0)));

        let open_fds = fs::read_dir("/proc/self/fd").map(Iterator::count);
        values.push((&OPEN_FDS, open_fds.ok().map(|count| count as f64)));

        if let Some(limits) = read("/proc/self/limits") {
            values.push((&MAX_FDS, soft_limit(&limits, "Max open files")));
            values.push((&MAX_VSIZE, soft_limit(&limits, "Max address space")));
        }
        if let Some(netstat) = read("/proc/self/net/netstat") {
            let octets = |name| Some(ip_ext(&netstat, name).unwrap_or(0.0));
            values.push((&IN_BYTES, octets("InOctets")));
            values.push((&OUT_BYTES, octets("OutOctets")));
        }

        values
            .into_iter()
            .filter_map(|(metric, value)| Some(metric.collector(value?).collect()))
            .flatten()
            .collect()
    }
}

fn read(path: &str) -> Option<String> {
    fs::read_to_string(path).ok()
}

struct Stat {
    cpu_ticks: f64,
    start_ticks: f64,
    virtual_memory: f64,
}

impl Stat {
    fn parse(text: &str) -> Option<Self> {
        // The name of the program is in parentheses and may contain anything.
        let (_, after_name) = text.rsplit_once(')')?;
        let fields: Vec<&str> = after_name.split_whitespace().collect();
        // proc(5) counts from 1 and includes the pid and the name.
        let field = |number: usize| fields.get(number - 3)?.parse::<f64>().ok();
        Some(Stat {
            cpu_ticks: field(14)? + field(15)?,
            start_ticks: field(22)?,
            virtual_memory: field(23)?,
        })
    }
}

fn number_after(text: &str, label: &str) -> Option<f64> {
    let rest = text.lines().find_map(|line| line.strip_prefix(label))?;
    rest.split_whitespace().next()?.parse().ok()
}

fn soft_limit(limits: &str, label: &str) -> Option<f64> {
    let rest = limits.lines().find_map(|line| line.strip_prefix(label))?;
    match rest.split_whitespace().next()? {
        "unlimited" => Some(u64::MAX as f64),
        limit => limit.parse().ok(),
    }
}

/// The file has pairs of lines: the names, then the values.
fn ip_ext(netstat: &str, name: &str) -> Option<f64> {
    let mut lines = netstat
        .lines()
        .filter_map(|line| line.strip_prefix("IpExt:"));
    let position = lines
        .next()?
        .split_whitespace()
        .position(|each| each == name)?;
    lines.next()?.split_whitespace().nth(position)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_metrics_of_the_go_collector_are_exported() {
        let families = ProcessCollector::new().collect();
        let mut names: Vec<&str> = families.iter().map(MetricFamily::name).collect();
        names.sort_unstable();
        // From NewProcessCollector of client_golang 1.25.0.
        assert_eq!(
            names,
            [
                "process_cpu_seconds_total",
                "process_max_fds",
                "process_network_receive_bytes_total",
                "process_network_transmit_bytes_total",
                "process_open_fds",
                "process_resident_memory_bytes",
                "process_start_time_seconds",
                "process_virtual_memory_bytes",
                "process_virtual_memory_max_bytes",
            ]
        );
    }

    #[test]
    fn stat_is_read_after_the_name_of_the_program() {
        let text = "7 (a) b) S 1 7 7 0 -1 4194560 1 2 3 4 150 50 0 0 20 0 9 0 1234 5678 90 0";
        let stat = Stat::parse(text).unwrap();
        assert_eq!(stat.cpu_ticks, 200.0);
        assert_eq!(stat.start_ticks, 1234.0);
        assert_eq!(stat.virtual_memory, 5678.0);
    }

    #[test]
    fn limits_and_network_counters_are_read_by_name() {
        let limits = "Limit                     Soft Limit           Hard Limit           Units\n\
                      Max open files            1024                 524288               files\n\
                      Max address space         unlimited            unlimited            bytes\n";
        assert_eq!(soft_limit(limits, "Max open files"), Some(1024.0));
        assert_eq!(
            soft_limit(limits, "Max address space"),
            Some(18_446_744_073_709_551_615.0)
        );

        let netstat =
            "TcpExt: InOctets\nTcpExt: 9\nIpExt: InMcastPkts InOctets OutOctets\nIpExt: 1 22 333\n";
        assert_eq!(ip_ext(netstat, "InOctets"), Some(22.0));
        assert_eq!(ip_ext(netstat, "OutOctets"), Some(333.0));
        assert_eq!(ip_ext(netstat, "Missing"), None);
    }
}
