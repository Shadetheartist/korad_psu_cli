use clap::{Parser, Subcommand};
use korad_ka3005p_control::{KoradControl, KoradError};

/// CLI to control a Korad variable power supply
#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Serial device path (e.g., /dev/ttyACM0 or COM3)
    #[arg(short, long)]
    device: String,

    /// Baud rate
    #[arg(short = 'b', long, default_value_t = 19200)]
    baud: u32,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Identify the device
    Identify,

    /// Show status flags
    Status,

    /// Get voltage from a channel
    GetVoltage {
        #[arg(short, long)]
        channel: u8,
    },

    /// Set voltage for a channel
    SetVoltage {
        #[arg(short, long)]
        channel: u8,
        #[arg(short, long)]
        volts: f32,
    },

    /// Get current from a channel
    GetCurrent {
        #[arg(short, long)]
        channel: u8,
    },

    /// Set current for a channel
    SetCurrent {
        #[arg(short, long)]
        channel: u8,
        #[arg(short, long)]
        amps: f32,
    },

    /// Enable output
    EnableOutput,

    /// Disable output
    DisableOutput,

    /// Enable beep
    EnableBeep,

    /// Disable beep
    DisableBeep,

    /// Enable over-current protection
    EnableOcp,

    /// Disable over-current protection
    DisableOcp,

    /// Enable over-voltage protection
    EnableOvp,

    /// Disable over-voltage protection
    DisableOvp,

    /// Save settings to a memory bank
    Save {
        #[arg(short, long)]
        bank: u8,
    },

    /// Recall settings from a memory bank
    Recall {
        #[arg(short, long)]
        bank: u8,
    },

    /// Enable front panel lock
    EnableLock,

    /// Disable front panel lock
    DisableLock,
}

fn main() -> Result<(), KoradError> {
    let cli = Cli::parse();

    let mut korad = KoradControl::new(&cli.device, cli.baud)?;

    match cli.command {
        Commands::Identify => {
            println!("{}", korad.identify()?);
        }
        Commands::Status => {
            println!("{}", korad.status()?);
        }
        Commands::GetVoltage { channel } => {
            println!("{:.2} V", korad.get_voltage(channel)?);
        }
        Commands::SetVoltage { channel, volts } => {
            korad.set_voltage(channel, volts)?;
            println!("Voltage set to {:.2} V on CH{}", volts, channel);
        }
        Commands::GetCurrent { channel } => {
            println!("{:.3} A", korad.get_current(channel)?);
        }
        Commands::SetCurrent { channel, amps } => {
            korad.set_current(channel, amps)?;
            println!("Current set to {:.3} A on CH{}", amps, channel);
        }
        Commands::EnableOutput => {
            korad.enable_output()?;
            println!("Output Enabled");
        },
        Commands::DisableOutput => {
            korad.disable_output()?;
            println!("Output Disabled");
        },
        Commands::EnableBeep => {
            korad.enable_beep()?;
            println!("Beep Enabled");
        },
        Commands::DisableBeep => {
            korad.disable_beep()?;
            println!("Beep Disabled");
        },
        Commands::EnableOcp => {
            korad.enable_ocp()?;
            println!("OCP Enabled");
        },
        Commands::DisableOcp => {
            korad.disable_ocp()?;
            println!("OCP Disabled");
        },
        Commands::EnableOvp => {
            korad.enable_ovp()?;
            println!("OVP Enabled");
        },
        Commands::DisableOvp => {
            korad.disable_ovp()?;
            println!("OVP Disabled");
        },
        Commands::Save { bank } => {
            korad.save(bank)?;
            println!("Settings saved to bank {}", bank);
        },
        Commands::Recall { bank } => {
            korad.recall(bank)?;
            println!("Settings recalled from bank {}", bank);
        },
        Commands::EnableLock => {
            korad.enable_lock()?;
            println!("Manual UI locked");
        },
        Commands::DisableLock => {
            korad.disable_lock()?;
            println!("Manual UI unlocked");
        },
    }

    Ok(())
}
