use std::fmt::{Display, Formatter};
use std::time::Duration;
use crate::{Bank, Channel};

#[derive(Debug, Copy, Clone)]
pub enum Command {
    Status,
    Identify,
    OutputEnable(bool),
    Recall(Bank),
    Save(Bank),
    BeepEnable(bool),
    LockEnable(bool),
    OverCurrentProtection(bool),
    OverVoltageProtection(bool),
    SetCurrent(Channel, f32),
    SetVoltage(Channel, f32),
    GetCurrent(Channel),
    GetVoltage(Channel),
}

impl Display for Command {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let str = match self {
            Command::Status => "STATUS?".to_string(),
            Command::Identify => "*IDN?".to_string(),
            Command::OutputEnable(val) => format!("OUT{}", *val as u8),
            Command::Recall(bank) => format!("RCL{}", bank),
            Command::Save(bank) => format!("SAV{}", bank),
            Command::OverCurrentProtection(val) => format!("OCP{}", *val as u8),
            Command::OverVoltageProtection(val) => format!("OVP{}", *val as u8),
            Command::SetCurrent(channel, val) => format!("ISET{}:{:05.3}", channel, val),
            Command::SetVoltage(channel, val) => format!("VSET{}:{:05.2}", channel, val),
            Command::GetCurrent(channel) => format!("IOUT{}?", channel),
            Command::GetVoltage(channel) => format!("VOUT{}?", channel),
            Command::BeepEnable(val) => format!("BEEP{}", *val as u8),
            Command::LockEnable(val) => format!("LOCK{}", *val as u8)
        };

        f.write_str(str.as_str())
    }
}

impl Command {
    // these are absolute minimum viable values, which have been discovered experimentally.
    // i would imagine in some scenarios these minimums are too low for some hardware.
    // it may be correct to add some margin or scaling to these values to address slower devices.
    pub(crate) fn latency(&self) -> Duration {
        let ms = match self {
            Command::BeepEnable(_) => 70,

            Command::Status |
            Command::Identify => 60,

            Command::OutputEnable(_) |
            Command::Recall(_) |
            Command::Save(_) |
            Command::OverCurrentProtection(_) |
            Command::OverVoltageProtection(_) => 30,

            Command::SetCurrent(_, _) |
            Command::SetVoltage(_, _) |
            Command::GetCurrent(_) |
            Command::GetVoltage(_) => 30,

            Command::LockEnable(_) => 15,
        };

        Duration::from_millis(ms)
    }
}