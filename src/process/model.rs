#[derive(Debug, Clone)]
pub struct ProcessRow {
    pub pid: u32,
    pub start_time: u64,
    pub cpu: f32,
    pub mem_bytes: u64,
    pub cmd: String,
    pub cmd_lower: String,
    pub name: String,
    pub name_lower: String,
    pub parent_pid: Option<u32>,
}

impl ProcessRow {
    pub fn identity(&self) -> ProcessIdentity {
        ProcessIdentity {
            pid: self.pid,
            start_time: self.start_time,
        }
    }

    /// Text for the COMMAND column: full command line, or just the program name.
    pub fn command_label(&self, full: bool) -> &str {
        if full { &self.cmd } else { &self.name }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub start_time: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Pid,
    Cpu,
    Mem,
    Command,
}

impl SortColumn {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pid => "PID",
            Self::Cpu => "CPU",
            Self::Mem => "MEM",
            Self::Command => "CMD",
        }
    }

    /// Stable lowercase name used in the config file.
    pub fn config_key(self) -> &'static str {
        match self {
            Self::Pid => "pid",
            Self::Cpu => "cpu",
            Self::Mem => "mem",
            Self::Command => "command",
        }
    }

    pub fn from_config_key(key: &str) -> Option<Self> {
        match key {
            "pid" => Some(Self::Pid),
            "cpu" => Some(Self::Cpu),
            "mem" => Some(Self::Mem),
            "command" => Some(Self::Command),
            _ => None,
        }
    }
}

pub fn sort_processes(
    processes: &mut [ProcessRow],
    column: SortColumn,
    desc: bool,
    full_command: bool,
) {
    processes.sort_by(|a, b| {
        let ord = match column {
            SortColumn::Pid => a.pid.cmp(&b.pid),
            SortColumn::Cpu => a
                .cpu
                .partial_cmp(&b.cpu)
                .unwrap_or(std::cmp::Ordering::Equal),
            SortColumn::Mem => a.mem_bytes.cmp(&b.mem_bytes),
            SortColumn::Command if full_command => a.cmd_lower.cmp(&b.cmd_lower),
            SortColumn::Command => a.name_lower.cmp(&b.name_lower),
        };
        if desc { ord.reverse() } else { ord }
    });
}

pub fn filter_indices(processes: &[ProcessRow], filter: &str) -> Vec<usize> {
    if filter.is_empty() {
        return (0..processes.len()).collect();
    }
    let mut needle = filter.to_string();
    needle.make_ascii_lowercase();
    let needle_is_digits = !needle.is_empty() && needle.bytes().all(|b| b.is_ascii_digit());
    let mut pid_buf = [0u8; 10];
    processes
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            if p.cmd_lower.contains(&needle) || p.name_lower.contains(&needle) {
                return true;
            }
            if needle_is_digits {
                let s = format_pid(&mut pid_buf, p.pid);
                s.contains(&needle)
            } else {
                false
            }
        })
        .map(|(i, _)| i)
        .collect()
}

fn format_pid(buf: &mut [u8; 10], pid: u32) -> &str {
    let mut n = pid;
    let mut i = buf.len();
    if n == 0 {
        i -= 1;
        buf[i] = b'0';
    } else {
        while n > 0 {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    std::str::from_utf8(&buf[i..]).unwrap_or("")
}
