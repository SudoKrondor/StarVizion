//! Prints every device and Signal change, to check the input layer against real controllers.
//!
//! ```text
//! cargo run -p starvizion-input --example signals
//! ```
//!
//! Move axes, press buttons and hats, unplug and replug. Stop with Ctrl+C.

use std::thread;

use starvizion_input::{InputEvent, InputThread, SignalKind, SignalValue};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let main_thread = thread::current();
    let input = InputThread::start(move || main_thread.unpark())?;
    println!("Reading controllers. Ctrl+C to stop.");
    loop {
        thread::park();
        for event in input.events() {
            print_event(&event);
        }
    }
}

fn print_event(event: &InputEvent) {
    match event {
        InputEvent::DeviceAdded(info) => {
            let identity = &info.identity;
            println!(
                "ADDED   {:?} \"{}\" vid {:04x} pid {:04x} serial {} path {}",
                info.key,
                info.name,
                identity.vendor_id(),
                identity.product_id(),
                identity.serial().unwrap_or("(none)"),
                identity.path(),
            );
            println!("        axes {:?}", info.axes);
            println!("        buttons {:?}", info.buttons);
        }
        InputEvent::DeviceRemoved(key) => println!("REMOVED {key:?}"),
        InputEvent::UnreadControllers(unread) => {
            println!("NOT READ {}", unread.len());
            for controller in unread {
                println!(
                    "        \"{}\"\n        {}",
                    controller.name, controller.command
                );
            }
        }
        InputEvent::SignalChanged { signal, value } => {
            let kind = match signal.kind {
                SignalKind::Axis => "Axis",
                SignalKind::Button => "Button",
            };
            let value = match value {
                SignalValue::Axis(value) => format!("{value:+.4}"),
                SignalValue::Button(pressed) => if *pressed { "on" } else { "off" }.to_owned(),
            };
            println!("{:?} {kind} {}: {value}", signal.device, signal.number);
        }
    }
}
