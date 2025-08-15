#![allow(unused)]

mod command;

use std::fmt::{Display, Formatter};
use std::io::{Read};
use std::num::ParseFloatError;
use std::str::FromStr;
use std::thread;
use std::time::{Duration, Instant};
use serialport::{DataBits, FlowControl, Parity, SerialPort, StopBits};
use thiserror::Error;
use command::Command;

type Bank = u8;
type Channel = u8;

const TIMEOUT_DURATION_MILLIS: u64 = 30;

pub enum Mode {
    ConstantCurrent,
    ConstantVoltage,
}

impl Display for Mode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Mode::ConstantCurrent => f.write_str("CC"),
            Mode::ConstantVoltage => f.write_str("CV"),
        }
    }
}

pub struct Flags {
    raw_flags: u8,
    pub channel_1_mode: Mode,
    pub channel_2_mode: Mode,
    pub beep_enabled: bool,
    pub output_enabled: bool,
    pub over_current_protection_enabled: bool,
    pub over_voltage_protection_enabled: bool,
}

impl From<u8> for Flags {
    fn from(flags: u8) -> Self {
        let channel_1_mode = if (flags & 1) == 1 {
            Mode::ConstantVoltage
        } else {
            Mode::ConstantCurrent
        };

        let channel_2_mode = if ((flags << 1) & 1) == 1 {
            Mode::ConstantVoltage
        } else {
            Mode::ConstantCurrent
        };

        let beep_enabled = (flags >> 4) & 1 != 0;
        let over_current_protection_enabled = (flags >> 5) & 1 != 0;
        let output_enabled = (flags >> 6) & 1 != 0;
        let over_voltage_protection_enabled = (flags >> 7) & 1 != 0;

        Flags {
            raw_flags: flags,
            channel_1_mode,
            channel_2_mode,
            beep_enabled,
            output_enabled,
            over_current_protection_enabled,
            over_voltage_protection_enabled,
        }
    }
}


impl Display for Flags {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(
            format_args!("CH1: {}, CH2: {}, OUT: {}, BEEP: {}, OCP: {}, OVP: {} [{:08b}]",
                         self.channel_1_mode,
                         self.channel_2_mode,
                         self.output_enabled,
                         self.beep_enabled,
                         self.over_current_protection_enabled,
                         self.over_voltage_protection_enabled,
                         self.raw_flags
            )
        )
    }
}


pub struct KoradControl {
    ready_at: Instant,
    port: Box<dyn SerialPort>,
}

#[derive(Error, Debug)]
pub enum KoradError {
    #[error("io error: {0}")]
    IOError(#[from] std::io::Error),
    #[error("serial port error: {0}")]
    SerialError(#[from] serialport::Error),
    #[error("parsing error: {0}")]
    ParseError(#[from] ParseFloatError),
    #[error("did not receive any response data from the device")]
    NoResponse
}

impl KoradControl {
    pub fn new<'a>(device: impl Into<std::borrow::Cow<'a, str>>, baud_rate: u32) -> Result<Self, KoradError> {
        let port = serialport::new(device, baud_rate)
            .timeout(Duration::from_millis(TIMEOUT_DURATION_MILLIS))
            .data_bits(DataBits::Eight)
            .stop_bits(StopBits::One)
            .parity(Parity::None)
            .flow_control(FlowControl::Hardware)
            .open()?;


        Ok(Self {
            port,
            ready_at: Instant::now(),
        })
    }

    // The KORAD device does not accept commands without a slight delay between them,
    // so the commands must be rate limited. I've tested this experimentally to find an approximate minimum.
    fn block_until_device_ready(&self) {
        let wait_time = self.ready_at - Instant::now();
        if wait_time.as_millis() > 0 {
            thread::sleep(wait_time);
        }
    }

    pub fn write_command(&mut self, command: Command) -> Result<(), KoradError> {
        self.block_until_device_ready();
        self.port.write_all(command.to_string().as_bytes())?;
        self.port.flush()?;
        self.ready_at = Instant::now() + command.latency();
        Ok(())
    }

    pub fn read_response(&mut self) -> Result<Vec<u8>, KoradError> {
        let mut result: Vec<u8> = Vec::new();
        let mut is_done = false;
        while !is_done {
            let mut intermediate_buffer: Vec<u8> = vec![0; 8];
            match self.port.read(&mut intermediate_buffer) {
                Ok(count) => {
                    result.extend(intermediate_buffer.drain(..count));
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {
                    is_done = true;
                }
                Err(e) => {
                    return Err(e.into())
                }
            };
        }
        Ok(result)
    }

    pub fn execute(&mut self, command: Command) -> Result<Vec<u8>, KoradError> {
        self.write_command(command)?;
        self.read_response()
    }

    pub fn execute_str(&mut self, command: Command) -> Result<String, KoradError> {
        let bytes = self.execute(command)?;

        let str: String = bytes
            .iter()
            .copied()
            .filter(|&b| b.is_ascii_graphic() || b.is_ascii_whitespace())
            .map(char::from)
            .collect();

        if str.is_empty() {
            return Err(KoradError::NoResponse);
        }

        Ok(str)
    }

    pub fn execute_f32(&mut self, command: Command) -> Result<f32, KoradError> {
        let str = self.execute_str(command)?;
        let parsed = f32::from_str(&str)?;
        Ok(parsed)
    }

    pub fn status(&mut self) -> Result<Flags, KoradError> {
        let bytes = self.execute(Command::Status)?;

        let byte = if let Some(byte) = bytes.first() {
            *byte
        } else {
            return Err(KoradError::NoResponse)
        };

        let flags = Flags::from(byte);
        Ok(flags)
    }

    pub fn identify(&mut self) -> Result<String, KoradError> {
        self.execute_str(Command::Identify)
    }

    pub fn enable_lock(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::LockEnable(true))
    }

    pub fn disable_lock(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::LockEnable(false))
    }

    pub fn enable_beep(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::BeepEnable(true))
    }

    pub fn disable_beep(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::BeepEnable(false))
    }

    pub fn get_voltage(&mut self, channel: Channel) -> Result<f32, KoradError> {
        self.execute_f32(Command::GetVoltage(channel))
    }

    pub fn set_voltage(&mut self, channel: Channel, voltage: f32) -> Result<(), KoradError> {
        self.write_command(Command::SetVoltage(channel, voltage))
    }

    pub fn get_current(&mut self, channel: Channel) -> Result<f32, KoradError> {
        self.execute_f32(Command::GetCurrent(channel))
    }

    pub fn set_current(&mut self, channel: Channel, current: f32) -> Result<(), KoradError> {
        self.write_command(Command::SetCurrent(channel, current))
    }

    pub fn enable_ocp(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::OverCurrentProtection(true))
    }

    pub fn disable_ocp(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::OverCurrentProtection(false))
    }

    pub fn enable_ovp(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::OverVoltageProtection(true))
    }

    pub fn disable_ovp(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::OverVoltageProtection(false))
    }

    pub fn save(&mut self, bank: Bank) -> Result<(), KoradError> {
        self.write_command(Command::Save(bank))
    }

    pub fn recall(&mut self, bank: Bank) -> Result<(), KoradError> {
        self.write_command(Command::Recall(bank))
    }

    pub fn enable_output(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::OutputEnable(true))
    }

    pub fn disable_output(&mut self) -> Result<(), KoradError> {
        self.write_command(Command::OutputEnable(false))
    }
}

/// Be careful when testing!
/// These tests enable output to allow for feedback from the status command.
/// All tests assume V+ and V- are connected via a 100 Ohm resistor.
#[cfg(test)]
mod tests {
    use serial_test::serial;
    use super::*;

    fn real_korad_instance() -> KoradControl {
        let device = "/dev/ttyACM0";
        KoradControl::new(device, 19200)
            .expect(format!("a working korad device must be on {device} in order to test").as_str())
    }

    // some commands (get voltage/current) are tied to reality, not the programmed value.
    // so we need to allow for some time for reality to settle.
    fn let_settle(){
        thread::sleep(Duration::from_millis(500));
    }

    #[test]
    #[serial]
    fn test_ident() {
        let mut korad_control = real_korad_instance();
        for _ in 0..10 {
            let ident = korad_control.identify().unwrap();
            assert!(ident.contains("KORAD"));
        }
    }

    #[test]
    #[serial]
    fn test_status() {
        let mut korad_control = real_korad_instance();
        for _ in 0..10 {
            korad_control.status().unwrap();
            // nothing to assert really, just need to check if it fails
        }
    }

    #[test]
    #[serial]
    fn test_voltage() {
        let mut korad_control = real_korad_instance();
        korad_control.write_command(Command::SetVoltage(1, 5.0)).unwrap();
        korad_control.write_command(Command::OutputEnable(true)).unwrap();

        let_settle();
        let val = korad_control.execute_f32(Command::GetVoltage(1)).unwrap();
        korad_control.write_command(Command::OutputEnable(false)).unwrap();

        assert_eq!(5.00, val);
    }

    #[test]
    #[serial]
    fn test_current() {
        let mut korad_control = real_korad_instance();
        korad_control.write_command(Command::SetVoltage(1, 3.0)).unwrap();
        korad_control.write_command(Command::SetCurrent(1, 0.1)).unwrap();
        korad_control.write_command(Command::OutputEnable(true)).unwrap();

        let_settle();
        let val = korad_control.execute_f32(Command::GetCurrent(1)).unwrap();
        korad_control.write_command(Command::OutputEnable(false)).unwrap();

        assert!(val > 0.02);
        assert!(val < 0.04);
    }

    #[test]
    #[serial]
    fn test_save_recall() {
        let mut korad_control = real_korad_instance();

        korad_control.set_voltage(1, 3.0).unwrap();
        korad_control.save(1).unwrap();
        korad_control.enable_output().unwrap();
        let_settle();
        assert_eq!(korad_control.get_voltage(1).unwrap(), 3.0);

        korad_control.set_voltage(1, 2.0).unwrap();
        korad_control.save(2).unwrap();
        korad_control.enable_output().unwrap();
        let_settle();
        assert_eq!(korad_control.get_voltage(1).unwrap(), 2.0);

        korad_control.recall(1).unwrap();
        korad_control.enable_output().unwrap();
        let_settle();
        assert_eq!(korad_control.get_voltage(1).unwrap(), 3.0);

        korad_control.recall(2).unwrap();
        korad_control.enable_output().unwrap();
        let_settle();
        assert_eq!(korad_control.get_voltage(1).unwrap(), 2.0);

        korad_control.disable_output().unwrap();

        // should be unlocked at the end
    }


    #[test]
    #[serial]
    fn test_lock() {
        let mut korad_control = real_korad_instance();
        for _ in 0..10 {
            korad_control.enable_lock().unwrap();
            korad_control.disable_lock().unwrap();
        }
        // should be unlocked at the end
    }

    #[test]
    #[serial]
    fn test_beep() {
        let mut korad_control = real_korad_instance();

        korad_control.disable_beep().unwrap();
        assert_eq!(korad_control.status().unwrap().beep_enabled, false);

        korad_control.enable_beep().unwrap();
        assert_eq!(korad_control.status().unwrap().beep_enabled, true);

        // spamming to check latency
        for _ in 0..10 {
            korad_control.disable_beep().unwrap();
            korad_control.enable_beep().unwrap();
        }
        assert_eq!(korad_control.status().unwrap().beep_enabled, true);
    }

    #[test]
    #[serial]
    fn test_output() {
        let mut korad_control = real_korad_instance();
        for _ in 0..10 {
            korad_control.enable_output().unwrap();
            korad_control.disable_output().unwrap();
        }
        // should not be outputting at the end
    }

    #[test]
    #[serial]
    fn test_voltage_ramp() {
        let mut korad_control = real_korad_instance();

        korad_control.write_command(Command::SetCurrent(1, 0.1))
            .expect("current setting should work as a prerequisite for this test");

        korad_control.write_command(Command::OutputEnable(true))
            .expect("output should be enabled");

        let steps = 10;
        for i in 0..=steps {
            let command = Command::SetVoltage(1, 5.0 * (i as f32 / steps as f32));
            korad_control.write_command(command).unwrap();
        }

        let_settle();

        let end_voltage = korad_control.execute_f32(Command::GetVoltage(1)).unwrap();

        korad_control.write_command(Command::OutputEnable(false))
            .expect("output should be disabled");


        assert_eq!(end_voltage, 5.0);
    }
}
