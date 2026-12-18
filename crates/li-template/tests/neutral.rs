// The neutral template writes exactly the bytes the scaffold wrote before templates existed.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod legacy;

use std::collections::BTreeMap;

use li_template::{ApplyOptions, Catalog, Kind, Params, Value, apply, plan};

fn resolve(id: &str, name: &str, publisher: &str) -> (li_template::Template, Params) {
	let catalog = Catalog::bundled();
	assert!(catalog.problems().is_empty(), "{:?}", catalog.problems());
	let template = catalog.get(Kind::Project, "neutral").unwrap().clone();
	let given: BTreeMap<String, Value> = [
		("product.id", id),
		("product.name", name),
		("product.publisher", publisher),
	]
	.into_iter()
	.map(|(k, v)| (k.to_owned(), Value::Text(v.to_owned())))
	.collect();
	let params = Params::resolve(&template, given).unwrap();
	(template, params)
}

#[test]
fn neutral_matches_the_old_scaffold_byte_for_byte() {
	for (id, name, publisher) in [
		("hq.test.demo", "Demo", "Test"),
		("example.my-app", "My App", "Unknown publisher"),
		("com.acme.widget_pro", "Widget Pro 2", "Acme, Inc. & Sons"),
		("a.b", "Ünïcode Näme — dash", "Liminal HQ"),
	] {
		let (template, params) = resolve(id, name, publisher);
		let dest = std::path::Path::new("installer");
		let planned = plan(&template, &params, dest, &ApplyOptions::default()).unwrap();
		let got: BTreeMap<String, Vec<u8>> =
			planned.into_iter().map(|w| (w.path, w.bytes)).collect();
		let old = legacy::files(&legacy::InitOptions {
			id: id.into(),
			name: name.into(),
			publisher: publisher.into(),
			force: false,
		});
		let want: BTreeMap<String, Vec<u8>> =
			old.into_iter().map(|(p, c)| (p, c.into_bytes())).collect();
		assert_eq!(
			got.keys().collect::<Vec<_>>(),
			want.keys().collect::<Vec<_>>(),
			"the same files for {id}"
		);
		for (path, bytes) in &want {
			assert_eq!(
				String::from_utf8_lossy(&got[path]),
				String::from_utf8_lossy(bytes),
				"{path} for {id}"
			);
			assert_eq!(&got[path], bytes, "{path} for {id}");
		}
	}
}

#[test]
fn applying_writes_the_planned_files_and_refuses_an_existing_project() {
	let (template, params) = resolve("hq.test.demo", "Demo", "Test");
	let tmp = tempfile::tempdir().unwrap();
	let dest = tmp.path().join("installer");
	let written = apply(&template, &params, &dest, &ApplyOptions::default()).unwrap();
	assert_eq!(written.len(), 8);
	assert_eq!(
		std::fs::read_to_string(dest.join("installer.toml")).unwrap(),
		legacy::files(&legacy::InitOptions {
			id: "hq.test.demo".into(),
			name: "Demo".into(),
			publisher: "Test".into(),
			force: false,
		})[0]
			.1
	);
	let err = apply(&template, &params, &dest, &ApplyOptions::default()).unwrap_err();
	assert_eq!(err.kind, li_template::ErrorKind::Exists);
	apply(&template, &params, &dest, &ApplyOptions { force: true }).unwrap();
}
