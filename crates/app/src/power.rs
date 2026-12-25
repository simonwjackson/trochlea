//! Whether the device is charging. The night's work waits for that (D48).

use std::{
    fmt::Debug,
    fs,
    path::{Path, PathBuf},
};

pub trait Power: Debug + Send + Sync {
    fn is_charging(&self) -> bool;
}

/// As Linux tells it, in a folder for each battery and each socket.
#[derive(Clone, Debug)]
pub struct InFiles(pub PathBuf);

impl Default for InFiles {
    fn default() -> Self {
        Self("/sys/class/power_supply".into())
    }
}

fn word(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(name))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

impl Power for InFiles {
    /// A computer without a battery is always at the socket. A full battery at the socket counts as charging: there is
    /// nothing to save then.
    fn is_charging(&self) -> bool {
        let supplies = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let (mut batteries, mut plugged) = (0, false);
        for supply in supplies {
            let supply = supply.path();
            // The battery of a mouse says nothing about this computer.
            if word(&supply, "scope") == "Device" {
                continue;
            }
            if word(&supply, "type") == "Battery" {
                batteries += 1;
                plugged |= matches!(word(&supply, "status").as_str(), "Charging" | "Full");
            } else {
                // 2: another of several sockets.
                plugged |= matches!(word(&supply, "online").as_str(), "1" | "2");
            }
        }
        plugged || batteries == 0
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn is_charging(supplies: &[(&str, &[(&str, &str)])]) -> bool {
        let folder = tempfile::tempdir().unwrap();
        for (name, words) in supplies {
            let supply = folder.path().join(name);
            fs::create_dir(&supply).unwrap();
            for (name, word) in *words {
                fs::write(supply.join(name), format!("{word}\n")).unwrap();
            }
        }
        InFiles(folder.path().to_owned()).is_charging()
    }

    #[test]
    fn d48_a_phone_charges_at_its_cable_and_a_desktop_always() {
        let battery = |status| [("type", "Battery"), ("status", status)];
        assert!(is_charging(&[]), "no battery at all");
        assert!(is_charging(&[("bat", &battery("Charging"))]));
        assert!(is_charging(&[("bat", &battery("Full"))]));
        assert!(!is_charging(&[
            ("bat", &battery("Discharging")),
            ("usb", &[("type", "USB"), ("online", "0")]),
        ]));
        // At 80 % some phones stop to charge, and the cable is still there.
        assert!(is_charging(&[
            ("bat", &battery("Not charging")),
            ("usb", &[("type", "USB"), ("online", "1")]),
        ]));
        let mouse = [
            ("type", "Battery"),
            ("scope", "Device"),
            ("status", "Discharging"),
        ];
        assert!(
            is_charging(&[("mouse", &mouse)]),
            "a desktop with a mouse without a cable"
        );
    }
}
