// The host simulator keeps every path of the install below its root.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use li_retro::sim::HostPlatform;

#[test]
fn a_path_cannot_leave_the_root() {
	let root = tempfile::tempdir().unwrap();
	let p = HostPlatform::new(root.path(), Vec::new());
	for path in [
		"C:\\..\\..\\etc\\passwd",
		"C:\\APP\\..\\..\\..\\outside.txt",
		"..\\..\\x",
		"/../../x",
		"C:\\.\\APP\\.\\X",
	] {
		let host = p.host(path);
		assert!(
			host.starts_with(root.path()),
			"{path} -> {}",
			host.display()
		);
	}
	assert_eq!(p.host("C:\\APP\\..\\X"), root.path().join("X"));
	assert_eq!(p.host("C:\\.\\APP\\X"), root.path().join("APP").join("X"));
}
