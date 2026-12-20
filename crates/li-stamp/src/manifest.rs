// The application manifest: the execution level, and the classic look kept on purpose.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The manifest is fixed text with one choice in it, the execution level. It has `trustInfo` in
//! the `asm.v2` namespace (which Windows XP before Service Pack 2 also reads), the Vista to 10
//! `supportedOS` ids, and nothing else: no common controls 6 dependency, so the setup program
//! keeps the Windows 95 look everywhere, and no `dpiAware`, because its layout is in fixed
//! pixels and Windows should scale it. Windows 95 to Me and 2000 ignore the resource.

/// What the elevation prompt does for the program on Vista and later.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ExecutionLevel {
	/// Runs as the person who started it.
	AsInvoker,
	/// Elevates when the person is an administrator, else runs as them.
	HighestAvailable,
	/// Always elevates: the setup program writes to Program Files and `HKLM`.
	#[default]
	RequireAdministrator,
}

impl ExecutionLevel {
	/// The `level` attribute's value.
	pub fn as_str(self) -> &'static str {
		match self {
			ExecutionLevel::AsInvoker => "asInvoker",
			ExecutionLevel::HighestAvailable => "highestAvailable",
			ExecutionLevel::RequireAdministrator => "requireAdministrator",
		}
	}
}

/// How the setup program asks Windows to draw it on Windows XP and later.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Look {
	/// Depend on common controls 6, so buttons, boxes and progress bars take the system's visual style.
	pub visual_styles: bool,
	/// Declare the program per-monitor DPI aware (version 2, falling back to per-monitor and system), so
	/// Windows stops stretching its pixels and the program scales its own layout.
	pub dpi_aware: bool,
}

/// The `supportedOS` ids, Vista to 10 (10 covers 11).
pub const SUPPORTED_OS: [(&str, &str); 5] = [
	("Windows Vista", "{e2011457-1546-43c5-a5fe-008deee3d3f0}"),
	("Windows 7", "{35138b9a-5d96-4fbd-8e2d-a2440225f93a}"),
	("Windows 8", "{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"),
	("Windows 8.1", "{1f676c76-80e1-4239-95bb-83d0f6d0da78}"),
	("Windows 10", "{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"),
];

/// The `RT_MANIFEST` resource: UTF-8 without a byte order mark, CRLF line ends.
pub fn manifest(level: ExecutionLevel) -> Vec<u8> {
	manifest_with_look(level, Look::default())
}

/// The `RT_MANIFEST` resource with a [`Look`]: the same text, plus the common controls 6 dependency and
/// the DPI awareness when asked. Windows 95 to Me and 2000 ignore both.
pub fn manifest_with_look(level: ExecutionLevel, look: Look) -> Vec<u8> {
	let mut lines = vec![
		"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>".to_string(),
		"<assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\">".into(),
		"\t<trustInfo xmlns=\"urn:schemas-microsoft-com:asm.v2\">".into(),
		"\t\t<security>".into(),
		"\t\t\t<requestedPrivileges>".into(),
		format!(
			"\t\t\t\t<requestedExecutionLevel level=\"{}\" uiAccess=\"false\"/>",
			level.as_str()
		),
		"\t\t\t</requestedPrivileges>".into(),
		"\t\t</security>".into(),
		"\t</trustInfo>".into(),
		"\t<compatibility xmlns=\"urn:schemas-microsoft-com:compatibility.v1\">".into(),
		"\t\t<application>".into(),
	];
	for (name, id) in SUPPORTED_OS {
		lines.push(format!("\t\t\t<!-- {name} -->"));
		lines.push(format!("\t\t\t<supportedOS Id=\"{id}\"/>"));
	}
	lines.push("\t\t</application>".into());
	lines.push("\t</compatibility>".into());
	if look.visual_styles {
		lines.push("\t<dependency>".into());
		lines.push("\t\t<dependentAssembly>".into());
		lines.push(
			"\t\t\t<assemblyIdentity type=\"win32\" name=\"Microsoft.Windows.Common-Controls\" version=\"6.0.0.0\" processorArchitecture=\"*\" publicKeyToken=\"6595b64144ccf1df\" language=\"*\"/>".into(),
		);
		lines.push("\t\t</dependentAssembly>".into());
		lines.push("\t</dependency>".into());
	}
	if look.dpi_aware {
		lines.push("\t<application xmlns=\"urn:schemas-microsoft-com:asm.v3\">".into());
		lines.push("\t\t<windowsSettings>".into());
		lines.push("\t\t\t<dpiAware xmlns=\"http://schemas.microsoft.com/SMI/2005/WindowsSettings\">true/pm</dpiAware>".into());
		lines.push("\t\t\t<dpiAwareness xmlns=\"http://schemas.microsoft.com/SMI/2016/WindowsSettings\">PerMonitorV2,PerMonitor</dpiAwareness>".into());
		lines.push("\t\t</windowsSettings>".into());
		lines.push("\t</application>".into());
	}
	lines.push("</assembly>".into());
	let mut text = lines.join("\r\n");
	text.push_str("\r\n");
	text.into_bytes()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_look_adds_the_dependency_and_the_dpi_awareness() {
		let plain = manifest_with_look(ExecutionLevel::AsInvoker, Look::default());
		assert_eq!(plain, manifest(ExecutionLevel::AsInvoker));
		let m = String::from_utf8(manifest_with_look(
			ExecutionLevel::AsInvoker,
			Look {
				visual_styles: true,
				dpi_aware: true,
			},
		))
		.unwrap();
		assert!(m.contains("Microsoft.Windows.Common-Controls"));
		assert!(m.contains("PerMonitorV2"));
	}

	#[test]
	fn the_level_is_the_one_choice() {
		let m = String::from_utf8(manifest(ExecutionLevel::default())).unwrap();
		assert!(m.contains("level=\"requireAdministrator\""));
		assert!(m.contains("urn:schemas-microsoft-com:asm.v2"));
		assert!(!m.contains("Common-Controls"));
		assert!(!m.contains("dpiAware"));
		let a = String::from_utf8(manifest(ExecutionLevel::AsInvoker)).unwrap();
		assert!(a.contains("level=\"asInvoker\""));
		assert_eq!(m.matches("supportedOS Id").count(), 5);
	}
}
