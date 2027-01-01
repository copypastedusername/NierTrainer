use std::env;
use std::process::Command;

fn git_commit() -> String {
    let head = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    if head.is_empty() {
        return String::new();
    }

    let dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| !o.stdout.is_empty())
        .unwrap_or(false);

    if dirty {
        format!("{head}-dirty")
    } else {
        head
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/NierTrainer.ico");
    println!("cargo:rerun-if-changed=.git/HEAD");

    let commit = git_commit();
    println!("cargo:rustc-env=NIER_BUILD_COMMIT={commit}");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let no_admin = env::var("CARGO_FEATURE_NO_ADMIN").is_ok();
    let exec_level = if no_admin {
        "asInvoker"
    } else {
        "requireAdministrator"
    };

    let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "2.0.0".into());
    let asm_ver = format!("{pkg_ver}.0");
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity version="{asm_ver}" processorArchitecture="*" name="NierTrainer" type="win32"/>
  <description>NieR:Automata trainer</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="{exec_level}" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </asmv3:windowsSettings>
  </asmv3:application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
    </application>
  </compatibility>
</assembly>"#
    );

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/NierTrainer.ico");
    res.set("FileDescription", "NieR:Automata trainer");
    res.set("ProductName", "NierTrainer");
    res.set("FileVersion", &pkg_ver);
    res.set("ProductVersion", &pkg_ver);
    res.set("OriginalFilename", "NierTrainer.exe");
    res.set_manifest(&manifest);

    if let Err(e) = res.compile() {
        println!("cargo:warning=winresource compile failed: {e}");
    }
}
