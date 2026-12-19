//! Detecting the installed GPU vendors and opening their control panels,
//! where users add custom resolutions.

use std::collections::BTreeSet;
use std::os::windows::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::win::open_url;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
}

impl GpuVendor {
    pub const ALL: [Self; 3] = [Self::Nvidia, Self::Amd, Self::Intel];

    /// Name of the vendor's graphics software, as shown on its button.
    pub fn software_name(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA Control Panel",
            Self::Amd => "AMD Software",
            Self::Intel => "Intel Graphics Software",
        }
    }

    /// Where to add a custom resolution in that software.
    pub fn custom_resolution_path(self) -> &'static str {
        match self {
            Self::Nvidia => "Display › Change Resolution › Customize › Create Custom Resolution",
            Self::Amd => "Display › Custom Resolutions › Create New",
            Self::Intel => "Display › General › Resolution › + (create custom profile)",
        }
    }

    /// Opens the vendor's graphics software, or its help page when the
    /// software cannot be found. Blocks for up to a few seconds.
    pub fn open_software(self) {
        match self {
            Self::Nvidia => open_nvidia_control_panel(),
            Self::Amd => open_amd_software(),
            Self::Intel => open_intel_graphics_software(),
        }
    }
}

/// Runs a PowerShell command without flashing a console window and returns
/// what it printed. Only called from background threads.
fn run_powershell(command: &str) -> Option<String> {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", command])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Vendors found in `Win32_VideoController` names.
pub fn vendors_in(names: &str) -> BTreeSet<GpuVendor> {
    let names = names.to_lowercase();
    let mut vendors = BTreeSet::new();
    if names.contains("nvidia") {
        vendors.insert(GpuVendor::Nvidia);
    }
    if names.contains("amd") || names.contains("radeon") {
        vendors.insert(GpuVendor::Amd);
    }
    if names.contains("intel") {
        vendors.insert(GpuVendor::Intel);
    }
    vendors
}

/// GPU vendors installed in this PC. Empty when detection fails.
pub fn detect_gpu_vendors() -> BTreeSet<GpuVendor> {
    run_powershell("Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name")
        .map(|out| vendors_in(&out))
        .unwrap_or_default()
}

fn open_apps_folder_entry(aumid: &str) -> bool {
    Command::new("explorer.exe")
        .arg(format!("shell:AppsFolder\\{aumid}"))
        .spawn()
        .is_ok()
}

/// Launches the first Store (`AppX`) package whose name contains `name_like`
/// (and whose publisher contains `publisher_like`, when given).
fn launch_appx_app(name_like: &str, publisher_like: &str) -> bool {
    let publisher_clause = if publisher_like.is_empty() {
        String::new()
    } else {
        format!(" -and $_.Publisher -like '*{publisher_like}*'")
    };
    let command = format!(
        "$pkg = Get-AppxPackage | Where-Object {{ $_.Name -like '*{name_like}*'{publisher_clause} }} \
         | Select-Object -First 1; \
         if ($pkg) {{ \
         $manifest = Get-AppxPackageManifest $pkg; \
         $appId = $manifest.Package.Applications.Application.Id; \
         Write-Output ($pkg.PackageFamilyName + '!' + $appId) \
         }}"
    );
    match run_powershell(&command) {
        Some(out) if !out.trim().is_empty() => open_apps_folder_entry(out.trim()),
        _ => false,
    }
}

/// Launches the first Start-menu app whose name contains one of the given
/// substrings, trying them in order.
fn launch_start_app(name_substrings: &[&str]) -> bool {
    for substring in name_substrings {
        let command = format!(
            "(Get-StartApps | Where-Object {{ $_.Name -like '*{substring}*' }} \
             | Select-Object -First 1 -ExpandProperty AppID)"
        );
        if let Some(out) = run_powershell(&command)
            && !out.trim().is_empty()
            && open_apps_folder_entry(out.trim())
        {
            return true;
        }
    }
    false
}

fn launch_exe(path: &str) -> bool {
    Path::new(path).exists() && Command::new(path).spawn().is_ok()
}

fn open_nvidia_control_panel() {
    if launch_exe(r"C:\Program Files\NVIDIA Corporation\Control Panel Client\nvcplui.exe") {
        return;
    }
    if launch_start_app(&["NVIDIA Control Panel"]) {
        return;
    }
    open_url("https://www.nvidia.com/en-us/geforce/guides/nvidia-control-panel-quick-start-guide/");
}

fn open_amd_software() {
    let paths = [
        r"C:\Program Files\AMD\CNext\CNext\RadeonSoftware.exe",
        r"C:\Program Files (x86)\AMD\CNext\CNext\RadeonSoftware.exe",
    ];
    if paths.iter().any(|p| launch_exe(p)) {
        return;
    }
    if launch_start_app(&["AMD Software", "Radeon Software", "Radeon"]) {
        return;
    }
    open_url("https://www.amd.com/en/resources/support-articles/faqs/DH-032.html");
}

fn open_intel_graphics_software() {
    if launch_appx_app("Graphics", "Intel") {
        return;
    }
    if launch_start_app(&[
        "Graphics Command Center",
        "Intel Graphics",
        "Command Center",
    ]) {
        return;
    }
    open_url("https://www.intel.com/content/www/us/en/support/articles/000090440/graphics.html");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_vendors_from_names() {
        let found = vendors_in("NVIDIA GeForce RTX 4070\r\nIntel(R) UHD Graphics 770\r\n");
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            vec![GpuVendor::Nvidia, GpuVendor::Intel]
        );
        assert_eq!(
            vendors_in("AMD Radeon RX 7800 XT")
                .into_iter()
                .collect::<Vec<_>>(),
            vec![GpuVendor::Amd]
        );
        assert!(vendors_in("Microsoft Basic Display Adapter").is_empty());
    }
}
