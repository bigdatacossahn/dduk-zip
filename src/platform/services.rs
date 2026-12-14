//! Finder right-click Quick Actions registration (`~/Library/Services/*.workflow`).

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;

/// Registered Finder Quick Actions: `(menu label, CLI flag)`.
pub const ACTIONS: [(&str, &str); 2] = [("뚝딱 압축하기", "--compress"), ("뚝딱 여기에 풀기", "--extract")];

fn services_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Library/Services")
}

fn workflow_path(menu: &str) -> PathBuf {
    services_dir().join(format!("{menu}.workflow"))
}

/// Stable binary path used when registering from a non-bundled development binary.
fn installed_program() -> PathBuf {
    crate::settings::config_dir().join("bin/dduk-zip")
}

pub fn is_registered() -> bool {
    ACTIONS.iter().all(|(menu, _)| workflow_path(menu).join("Contents/document.wflow").is_file())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn info_plist(menu: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>NSServices</key>
	<array>
		<dict>
			<key>NSBackgroundColorName</key>
			<string>background</string>
			<key>NSIconName</key>
			<string>NSActionTemplate</string>
			<key>NSMenuItem</key>
			<dict>
				<key>default</key>
				<string>{}</string>
			</dict>
			<key>NSMessage</key>
			<string>runWorkflowAsService</string>
			<key>NSSendFileTypes</key>
			<array>
				<string>public.item</string>
			</array>
		</dict>
	</array>
</dict>
</plist>
"#,
        xml_escape(menu)
    )
}

fn document_wflow(command: &str) -> String {
    let arg = |i: u32, name: &str, default: &str| {
        format!(
            "\t\t\t\t\t<key>{i}</key>\n\t\t\t\t\t<dict>\n\t\t\t\t\t\t<key>default value</key>\n\t\t\t\t\t\t{default}\n\t\t\t\t\t\t<key>name</key>\n\t\t\t\t\t\t<string>{name}</string>\n\t\t\t\t\t\t<key>required</key>\n\t\t\t\t\t\t<string>0</string>\n\t\t\t\t\t\t<key>type</key>\n\t\t\t\t\t\t<string>0</string>\n\t\t\t\t\t\t<key>uuid</key>\n\t\t\t\t\t\t<string>{i}</string>\n\t\t\t\t\t</dict>\n"
        )
    };
    let args = [
        arg(0, "inputMethod", "<integer>0</integer>"),
        arg(1, "CheckedForUserDefaultShell", "<false/>"),
        arg(2, "source", "<string></string>"),
        arg(3, "COMMAND_STRING", "<string></string>"),
        arg(4, "shell", "<string>/bin/sh</string>"),
    ]
    .concat();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>AMApplicationBuild</key>
	<string>534</string>
	<key>AMApplicationVersion</key>
	<string>2.10</string>
	<key>AMDocumentVersion</key>
	<string>2</string>
	<key>actions</key>
	<array>
		<dict>
			<key>action</key>
			<dict>
				<key>AMAccepts</key>
				<dict>
					<key>Container</key>
					<string>List</string>
					<key>Optional</key>
					<true/>
					<key>Types</key>
					<array>
						<string>com.apple.cocoa.string</string>
					</array>
				</dict>
				<key>AMActionVersion</key>
				<string>2.0.3</string>
				<key>AMApplication</key>
				<array>
					<string>Automator</string>
				</array>
				<key>AMParameterProperties</key>
				<dict>
					<key>COMMAND_STRING</key>
					<dict/>
					<key>CheckedForUserDefaultShell</key>
					<dict/>
					<key>inputMethod</key>
					<dict/>
					<key>shell</key>
					<dict/>
					<key>source</key>
					<dict/>
				</dict>
				<key>AMProvides</key>
				<dict>
					<key>Container</key>
					<string>List</string>
					<key>Types</key>
					<array>
						<string>com.apple.cocoa.string</string>
					</array>
				</dict>
				<key>ActionBundlePath</key>
				<string>/System/Library/Automator/Run Shell Script.action</string>
				<key>ActionName</key>
				<string>Run Shell Script</string>
				<key>ActionParameters</key>
				<dict>
					<key>COMMAND_STRING</key>
					<string>{cmd}</string>
					<key>CheckedForUserDefaultShell</key>
					<true/>
					<key>inputMethod</key>
					<integer>1</integer>
					<key>shell</key>
					<string>/bin/zsh</string>
					<key>source</key>
					<string></string>
				</dict>
				<key>BundleIdentifier</key>
				<string>com.apple.RunShellScript</string>
				<key>CFBundleVersion</key>
				<string>2.0.3</string>
				<key>CanShowSelectedItemsWhenRun</key>
				<false/>
				<key>CanShowWhenRun</key>
				<true/>
				<key>Category</key>
				<array>
					<string>AMCategoryUtilities</string>
				</array>
				<key>Class Name</key>
				<string>RunShellScriptAction</string>
				<key>InputUUID</key>
				<string>6F0E9A52-1B7C-4C55-9E0A-2D1B7E3C4A11</string>
				<key>Keywords</key>
				<array>
					<string>Shell</string>
					<string>Script</string>
				</array>
				<key>OutputUUID</key>
				<string>0B5D7C1E-8E2A-4F7B-A3C9-5E6F1D2A3B22</string>
				<key>UUID</key>
				<string>C4A1E2F3-7D6B-4E8A-9F0C-1B2D3E4F5A33</string>
				<key>UnlocalizedApplications</key>
				<array>
					<string>Automator</string>
				</array>
				<key>arguments</key>
				<dict>
{args}				</dict>
				<key>conversionLabel</key>
				<integer>0</integer>
				<key>isViewVisible</key>
				<integer>1</integer>
				<key>location</key>
				<string>309.000000:305.000000</string>
				<key>nibPath</key>
				<string>/System/Library/Automator/Run Shell Script.action/Contents/Resources/Base.lproj/main.nib</string>
			</dict>
			<key>isViewVisible</key>
			<integer>1</integer>
		</dict>
	</array>
	<key>connectors</key>
	<dict/>
	<key>workflowMetaData</key>
	<dict>
		<key>applicationBundleIDsByPath</key>
		<dict/>
		<key>applicationPaths</key>
		<array/>
		<key>inputTypeIdentifier</key>
		<string>com.apple.Automator.fileSystemObject</string>
		<key>outputTypeIdentifier</key>
		<string>com.apple.Automator.nothing</string>
		<key>presentationMode</key>
		<integer>15</integer>
		<key>processesInput</key>
		<false/>
		<key>serviceInputTypeIdentifier</key>
		<string>com.apple.Automator.fileSystemObject</string>
		<key>serviceOutputTypeIdentifier</key>
		<string>com.apple.Automator.nothing</string>
		<key>serviceProcessesInput</key>
		<false/>
		<key>systemImageName</key>
		<string>NSActionTemplate</string>
		<key>useAutomaticInputType</key>
		<false/>
		<key>workflowTypeIdentifier</key>
		<string>com.apple.Automator.servicesMenu</string>
	</dict>
</dict>
</plist>
"#,
        cmd = xml_escape(command)
    )
}

/// Writes a single Automator Quick Action bundle into `dir`.
pub fn write_workflow(dir: &std::path::Path, menu: &str, program: &str, switch: &str) -> io::Result<PathBuf> {
    let wf = dir.join(format!("{menu}.workflow"));
    let contents = wf.join("Contents");
    fs::create_dir_all(&contents)?;
    let command = format!("{} {switch} \"$@\" >/dev/null 2>&1 &", shell_quote(program));
    fs::write(contents.join("Info.plist"), info_plist(menu))?;
    fs::write(contents.join("document.wflow"), document_wflow(&command))?;
    Ok(wf)
}

fn refresh_services_menu() {
    let pbs = "/System/Library/CoreServices/pbs";
    let _ = Command::new(pbs).arg("-flush").status();
    let _ = Command::new(pbs).arg("-update").status();
}

/// Updates existing Quick Action workflows if the app moved or uses legacy plist keys.
pub fn repair_if_needed() {
    if !is_registered() {
        return;
    }
    let old = ACTIONS.iter().any(|(menu, _)| {
        fs::read_to_string(workflow_path(menu).join("Contents/Info.plist"))
            .map(|t| t.contains("NSRequiredContext"))
            .unwrap_or(false)
    });
    let moved = std::env::current_exe().is_ok_and(|me| {
        let me = me.to_string_lossy().to_string();
        me.contains(".app/Contents/MacOS/")
            && !me.starts_with("/Volumes/")
            && !me.contains("/AppTranslocation/")
            && ACTIONS.iter().any(|(menu, _)| {
                fs::read_to_string(workflow_path(menu).join("Contents/document.wflow"))
                    .map(|t| !t.contains(&xml_escape(&me)))
                    .unwrap_or(false)
            })
    });
    if old || moved || !menu_status_is_on() {
        let _ = register();
    }
}

/// Registers both Finder Quick Actions and enables them in `pbs` preferences.
pub fn register() -> io::Result<()> {
    let me = std::env::current_exe()?;
    let in_bundle = me.to_string_lossy().contains(".app/Contents/MacOS/");
    let program = if in_bundle { me.clone() } else { installed_program() };
    if !in_bundle && me != program {
        fs::create_dir_all(program.parent().expect("program path has a folder"))?;
        let tmp = program.with_extension("new");
        fs::copy(&me, &tmp)?;
        fs::rename(&tmp, &program)?;
    }
    let dir = services_dir();
    fs::create_dir_all(&dir)?;
    for (menu, switch) in ACTIONS {
        write_workflow(&dir, menu, &program.to_string_lossy(), switch)?;
    }
    set_menu_status(true)?;
    refresh_services_menu();
    Ok(())
}

fn status_key(menu: &str) -> String {
    format!("(null) - {menu} - runWorkflowAsService")
}

const STATUS_ON: &str = "<dict><key>enabled_context_menu</key><true/><key>enabled_services_menu</key><true/><key>presentation_modes</key><dict><key>ContextMenu</key><true/><key>FinderPreview</key><true/><key>ServicesMenu</key><true/><key>TouchBar</key><true/></dict></dict>";

fn pbs_export() -> Option<String> {
    let out = Command::new("defaults").args(["export", "pbs", "-"]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

fn menu_status_is_on() -> bool {
    pbs_export().is_some_and(|xml| ACTIONS.iter().all(|(menu, _)| xml.contains(&status_key(menu))))
}

fn set_menu_status(on: bool) -> io::Result<()> {
    let fail = || io::Error::other("메뉴 켜기 설정을 바꾸지 못했어요");
    let dir = crate::settings::config_dir();
    fs::create_dir_all(&dir)?;
    let file = dir.join("pbs-export.plist");
    fs::write(&file, pbs_export().ok_or_else(fail)?)?;
    let plutil = |args: &[&str]| {
        Command::new("plutil")
            .args(args)
            .arg(&file)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    if !plutil(&["-extract", "NSServicesStatus", "raw", "-o", "/dev/null"])
        && !plutil(&["-insert", "NSServicesStatus", "-dictionary"])
    {
        return Err(fail());
    }
    for (menu, _) in ACTIONS {
        let key = format!("NSServicesStatus.{}", status_key(menu));
        if on {
            if !plutil(&["-replace", &key, "-xml", STATUS_ON]) {
                return Err(fail());
            }
        } else {
            plutil(&["-remove", &key]);
        }
    }
    let imported = Command::new("defaults")
        .args(["import", "pbs"])
        .arg(&file)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if imported {
        Ok(())
    } else {
        Err(fail())
    }
}

/// Flushes services cache and restarts Finder so updated Quick Actions appear immediately.
pub fn restart_finder() {
    refresh_services_menu();
    let _ = Command::new("killall").arg("Finder").status();
}

/// Removes both Finder Quick Actions.
pub fn unregister() -> io::Result<()> {
    for (menu, _) in ACTIONS {
        let wf = workflow_path(menu);
        if wf.exists() {
            fs::remove_dir_all(wf)?;
        }
    }
    let _ = set_menu_status(false);
    refresh_services_menu();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workflow_files_are_valid_plists() {
        let dir = std::env::temp_dir().join(format!("ddukzip-wf-{}", std::process::id()));
        let wf = write_workflow(&dir, "테스트 압축", "/tmp/it's here/dduk-zip", "--compress").unwrap();
        for f in ["Info.plist", "document.wflow"] {
            let ok = Command::new("plutil").arg("-lint").arg(wf.join("Contents").join(f)).status().unwrap();
            assert!(ok.success(), "{f} is not a valid plist");
        }
        let text = fs::read_to_string(wf.join("Contents/document.wflow")).unwrap();
        assert!(text.contains("'/tmp/it'\\''s here/dduk-zip' --compress &quot;$@&quot;"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_workflows_for_manual_check() {
        let Some(out) = std::env::var_os("DDUKZIP_WF_OUT") else { return };
        let program = std::env::var("DDUKZIP_PROGRAM").expect("DDUKZIP_PROGRAM");
        for (menu, switch) in ACTIONS {
            write_workflow(std::path::Path::new(&out), menu, &program, switch).unwrap();
        }
    }
}
