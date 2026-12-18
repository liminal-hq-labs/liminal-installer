// The template format: parsing, parameters, filling, `when` blocks, binary files and path safety.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::path::Path;

use li_template::{
	ApplyOptions, Catalog, ErrorKind, Kind, Params, Template, TemplateFile, Value, apply,
	fill_files, plan,
};

const HEADER: &str =
	"[template]\nformat = 1\nkind = \"project\"\nid = \"demo\"\nversion = 3\nname = \"Demo\"\n";

fn file(path: &str, bytes: &[u8]) -> TemplateFile {
	TemplateFile {
		path: path.to_owned(),
		bytes: bytes.to_vec(),
	}
}

fn template(
	manifest_tail: &str,
	files: &[(&str, &[u8])],
) -> Result<Template, li_template::TemplateError> {
	let mut all = vec![file(
		"template.toml",
		format!("{HEADER}{manifest_tail}").as_bytes(),
	)];
	all.extend(files.iter().map(|(p, b)| file(p, b)));
	Template::parse(all)
}

const PARAMS: &str = r#"
[[param]]
id = "targets"
kind = "choice"
multi = true
choices = ["windows-x86", "dos-x86", "linux-x86_64"]
default = ["windows-x86"]

[[param]]
id = "style"
kind = "choice"
choices = ["plain", "fancy"]
default = "plain"

[[param]]
id = "sound"
kind = "bool"
default = false

[[param]]
id = "tagline"
kind = "text"
default = "Fast"
"#;

fn answers(extra: &[(&str, &str)]) -> Vec<(String, String)> {
	let mut v: Vec<(String, String)> = [
		("product.id", "hq.test.demo"),
		("product.name", "Demo"),
		("product.publisher", "Test"),
	]
	.iter()
	.chain(extra)
	.map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
	.collect();
	v.dedup();
	v
}

fn planned(t: &Template, extra: &[(&str, &str)]) -> BTreeMap<String, String> {
	let params = Params::resolve_text(t, &answers(extra)).unwrap();
	plan(t, &params, Path::new("out"), &ApplyOptions::default())
		.unwrap()
		.into_iter()
		.filter_map(|w| String::from_utf8(w.bytes).ok().map(|text| (w.path, text)))
		.collect()
}

#[test]
fn parse_refuses_what_it_cannot_read() {
	let kind = |r: Result<Template, li_template::TemplateError>| r.unwrap_err().kind;
	assert_eq!(kind(Template::parse(vec![])), ErrorKind::InvalidTemplate);
	let with = |manifest: &str| Template::parse(vec![file("template.toml", manifest.as_bytes())]);
	assert_eq!(kind(with("not toml [")), ErrorKind::InvalidTemplate);
	assert_eq!(
		kind(with(&HEADER.replace("project", "gadget"))),
		ErrorKind::InvalidTemplate,
		"an unknown kind"
	);
	let newer = with(&HEADER.replace("format = 1", "format = 2")).unwrap_err();
	assert_eq!(newer.kind, ErrorKind::NewerFormat);
	assert!(newer.message.contains("format 2"));
	assert_eq!(
		kind(with(&HEADER.replace("\"demo\"", "\"Bad Id\""))),
		ErrorKind::InvalidTemplate
	);
	assert_eq!(
		kind(template(
			"[[param]]\nid = \"Bad Id\"\nkind = \"text\"\n",
			&[]
		)),
		ErrorKind::InvalidTemplate,
		"a parameter with a bad id"
	);
	assert_eq!(
		kind(template(
			"[[param]]\nid = \"product.name\"\nkind = \"text\"\n",
			&[]
		)),
		ErrorKind::InvalidTemplate,
		"a reserved name"
	);
	assert_eq!(
		kind(template("[[param]]\nid = \"x\"\nkind = \"choice\"\n", &[])),
		ErrorKind::InvalidTemplate,
		"a choice with no choices"
	);
	assert_eq!(
		kind(template(
			"[[param]]\nid = \"x\"\nkind = \"choice\"\nchoices = [\"a\"]\ndefault = \"b\"\n",
			&[]
		)),
		ErrorKind::InvalidTemplate,
		"a default outside the choices"
	);
	assert_eq!(
		kind(template(
			"[[param]]\nid = \"x\"\nkind = \"text\"\nsurprise = 1\n",
			&[]
		)),
		ErrorKind::InvalidTemplate,
		"an unknown field"
	);
	assert_eq!(
		kind(template("", &[("files/../x.txt", b"")])),
		ErrorKind::PathEscape
	);
	assert!(template(PARAMS, &[]).is_ok());
}

#[test]
fn parameters_are_checked_against_their_declaration() {
	let t = template(PARAMS, &[]).unwrap();
	let err = |extra: &[(&str, &str)]| Params::resolve_text(&t, &answers(extra)).unwrap_err();
	assert_eq!(
		err(&[("product.id", "demo")]).kind,
		ErrorKind::InvalidParam,
		"not reverse-DNS"
	);
	assert_eq!(
		err(&[("product.name", "Say \"hi\"")]).kind,
		ErrorKind::InvalidParam
	);
	assert_eq!(
		err(&[("product.publisher", "  ")]).kind,
		ErrorKind::InvalidParam
	);
	assert_eq!(
		err(&[("style", "loud")]).kind,
		ErrorKind::InvalidParam,
		"outside the choices"
	);
	assert_eq!(err(&[("targets", "amiga")]).kind, ErrorKind::InvalidParam);
	assert_eq!(
		err(&[("sound", "yes")]).kind,
		ErrorKind::InvalidParam,
		"a bool is true or false"
	);
	assert_eq!(err(&[("tagline", "a\nb")]).kind, ErrorKind::InvalidParam);
	assert_eq!(err(&[("colour", "red")]).kind, ErrorKind::UnknownParam);
	let missing = Params::resolve_text(&t, &[]).unwrap_err();
	assert_eq!(missing.kind, ErrorKind::MissingParam);
	let ok = Params::resolve_text(
		&t,
		&answers(&[("targets", "dos-x86,linux-x86_64"), ("sound", "true")]),
	)
	.unwrap();
	assert_eq!(
		ok.get("targets"),
		Some(&Value::List(vec!["dos-x86".into(), "linux-x86_64".into()]))
	);
	assert_eq!(ok.get("product.slug"), Some(&Value::Text("demo".into())));
	assert!(matches!(ok.get("year"), Some(Value::Text(y)) if y.len() == 4));
}

#[test]
fn placeholders_are_filled_in_text_files_only_and_binary_files_are_copied() {
	let png = [
		0x89, b'P', b'N', b'G', b'{', b'{', b'p', b'r', b'o', b'd', b'u', b'c', b't', b'.', b'i',
		b'd', b'}', b'}', 0xff, 0x00,
	];
	let t = template(
		PARAMS,
		&[
			("files/a.toml", b"name = \"{{product.name}}\"\nid = \"{{ product.id }}\"\nslug = {{product.slug}}\n"),
			("files/script.lua", b"local t = {{1, 2}}\nprint(\"{{tagline}}\")\n"),
			("files/art/side.bmp", &png),
			("files/readme.rtf", b"{{product.name}} stays"),
		],
	)
	.unwrap();
	let out = planned(&t, &[]);
	assert_eq!(
		out["a.toml"],
		"name = \"Demo\"\nid = \"hq.test.demo\"\nslug = demo\n"
	);
	assert_eq!(
		out["script.lua"], "local t = {{1, 2}}\nprint(\"Fast\")\n",
		"lookalikes stay"
	);
	let params = Params::resolve_text(&t, &answers(&[])).unwrap();
	let writes = plan(&t, &params, Path::new("out"), &ApplyOptions::default()).unwrap();
	let bmp = writes.iter().find(|w| w.path == "art/side.bmp").unwrap();
	assert_eq!(bmp.bytes, png, "binary files are not touched");
	let rtf = writes.iter().find(|w| w.path == "readme.rtf").unwrap();
	assert_eq!(
		rtf.bytes, b"{{product.name}} stays",
		"only known text types are filled"
	);
}

#[test]
fn a_placeholder_with_no_parameter_is_an_error() {
	let t = template(PARAMS, &[("files/a.toml", b"x = \"{{produkt.name}}\"\n")]).unwrap();
	let params = Params::resolve_text(&t, &answers(&[])).unwrap();
	let err = plan(&t, &params, Path::new("out"), &ApplyOptions::default()).unwrap_err();
	assert_eq!(err.kind, ErrorKind::InvalidTemplate);
	assert!(err.message.contains("produkt.name"));
}

const WHEN_TOML: &[u8] = b"[product]\nid = \"x\"\n\n# template: when targets has \"dos-x86\"\n[[target]]\nid = \"dos\"\nrenderer = \"tui-retro\"\n\n[[target]]\nid = \"always\"\n\n# template: when targets has \"windows-x86\"\n[[target]]\nid = \"win\"\n\n# template: when not sound\n# template: end\n# template: when style is \"fancy\"\nfancy = true\nmore = true\n\ntail = 1\n";

#[test]
fn when_blocks_keep_or_drop_a_block_and_a_file() {
	let t = template(
		PARAMS,
		&[
			("files/installer.toml", WHEN_TOML),
			(
				"files/dos.txt",
				b"# template: when targets has \"dos-x86\"\nDOS only {{product.name}}\n",
			),
		],
	)
	.unwrap();
	let out = planned(&t, &[]);
	assert!(!out.contains_key("dos.txt"), "the file is left out");
	let toml = &out["installer.toml"];
	assert!(toml.contains("id = \"always\""));
	assert!(toml.contains("id = \"win\""));
	assert!(!toml.contains("id = \"dos\""), "{toml}");
	assert!(!toml.contains("fancy"), "{toml}");
	assert!(toml.contains("tail = 1"));
	assert!(
		!toml.contains("template:"),
		"markers never reach the output"
	);

	let out = planned(&t, &[("targets", "dos-x86"), ("style", "fancy")]);
	assert_eq!(out["dos.txt"], "DOS only Demo\n");
	let toml = &out["installer.toml"];
	assert!(
		toml.contains("id = \"dos\"") && !toml.contains("id = \"win\""),
		"{toml}"
	);
	assert!(toml.contains("fancy = true\nmore = true\n"), "{toml}");
	assert!(!toml.contains("template:"));
}

#[test]
fn bad_markers_and_conditions_are_errors() {
	for bad in [
		"# template: when nonsense\nx = 1\n",
		"# template: when targets has dos-x86\nx = 1\n",
		"# template: when sound is\nx = 1\n",
		"# template: when targets is \"a\" extra\nx = 1\n",
		"# template: end\n",
		"# template: ifdef x\n",
		"# template: when tagline\nx = 1\n",
		"x = 1\n# template: when sound has \"a\"\ny = 2\n",
	] {
		let t = template(PARAMS, &[("files/a.toml", bad.as_bytes())]).unwrap();
		let params = Params::resolve_text(&t, &answers(&[])).unwrap();
		let err = plan(&t, &params, Path::new("out"), &ApplyOptions::default());
		assert_eq!(err.unwrap_err().kind, ErrorKind::InvalidTemplate, "{bad:?}");
	}
}

#[test]
fn a_project_records_its_template_in_one_comment_line() {
	let t = template(
		PARAMS,
		&[(
			"files/installer.toml",
			b"[product]\nid = \"{{product.id}}\"\n",
		)],
	)
	.unwrap();
	let out = planned(&t, &[]);
	assert_eq!(
		out["installer.toml"],
		"# Made from the Studio template demo, version 3.\n[product]\nid = \"hq.test.demo\"\n"
	);
	let quiet = template("stamp = false\n", &[("files/installer.toml", b"x = 1\n")]).unwrap();
	assert_eq!(planned(&quiet, &[])["installer.toml"], "x = 1\n");
}

#[test]
fn a_template_cannot_write_outside_its_folder() {
	// A path with a parent part is refused when the template is read.
	for bad in [
		"files/../escape.txt",
		"files/a/../../escape.txt",
		"files//x.txt",
		"files/a\\b.txt",
		"/abs/x",
		"files/C:/x",
	] {
		let r = template("", &[(bad, b"x")]);
		assert_eq!(r.unwrap_err().kind, ErrorKind::PathEscape, "{bad}");
	}
	// A template folder with a link in it is refused when a person's folder is read.
	#[cfg(unix)]
	{
		let tmp = tempfile::tempdir().unwrap();
		let folder = tmp.path().join("project").join("demo");
		std::fs::create_dir_all(folder.join("files")).unwrap();
		std::fs::write(folder.join("template.toml"), HEADER).unwrap();
		std::os::unix::fs::symlink("/etc", folder.join("files").join("etc")).unwrap();
		let catalog = Catalog::with_dir(tmp.path());
		assert!(catalog.get(Kind::Project, "demo").is_err());
		assert!(
			catalog
				.problems()
				.iter()
				.any(|p| p.kind == ErrorKind::PathEscape)
		);
	}
}

#[cfg(unix)]
#[test]
fn applying_refuses_to_write_through_a_link_in_the_destination() {
	let t = template(
		PARAMS,
		&[
			("files/sub/a.toml", b"x = 1\n"),
			("files/top.toml", b"y = 1\n"),
		],
	)
	.unwrap();
	let params = Params::resolve_text(&t, &answers(&[])).unwrap();
	let tmp = tempfile::tempdir().unwrap();
	let outside = tmp.path().join("outside");
	std::fs::create_dir(&outside).unwrap();
	let dest = tmp.path().join("dest");
	std::fs::create_dir(&dest).unwrap();
	std::os::unix::fs::symlink(&outside, dest.join("sub")).unwrap();
	let err = apply(&t, &params, &dest, &ApplyOptions::default()).unwrap_err();
	assert_eq!(err.kind, ErrorKind::PathEscape);
	assert!(
		std::fs::read_dir(&outside).unwrap().next().is_none(),
		"nothing landed outside"
	);

	let dest2 = tmp.path().join("dest2");
	std::fs::create_dir(&dest2).unwrap();
	std::os::unix::fs::symlink(outside.join("target.toml"), dest2.join("top.toml")).unwrap();
	let err = apply(&t, &params, &dest2, &ApplyOptions::default()).unwrap_err();
	assert_eq!(err.kind, ErrorKind::PathEscape);
	assert!(!outside.join("target.toml").exists());
}

#[test]
fn page_and_theme_templates_are_not_applied_here_and_a_person_s_folder_is_listed_after_the_bundled()
{
	let tmp = tempfile::tempdir().unwrap();
	let folder = tmp.path().join("page").join("my-own-page");
	std::fs::create_dir_all(&folder).unwrap();
	std::fs::write(
		folder.join("template.toml"),
		"[template]\nformat = 1\nkind = \"page\"\nid = \"my-own-page\"\nversion = 1\nname = \"My own page\"\n",
	)
	.unwrap();
	let bad = tmp.path().join("project").join("broken");
	std::fs::create_dir_all(&bad).unwrap();
	std::fs::write(bad.join("template.toml"), "nope [").unwrap();
	let catalog = Catalog::with_dir(tmp.path());
	let ids: Vec<_> = catalog.list().iter().map(|t| t.id.as_str()).collect();
	assert!(
		ids.contains(&"neutral") && ids.contains(&"licence"),
		"bundled listed"
	);
	assert_eq!(
		ids.last(),
		Some(&"my-own-page"),
		"a person's own come after the bundled"
	);
	assert_eq!(catalog.problems().len(), 1, "{:?}", catalog.problems());
	let page = catalog.get(Kind::Page, "my-own-page").unwrap();
	let params = Params::resolve_text(page, &[]).unwrap();
	let err = plan(page, &params, Path::new("out"), &ApplyOptions::default()).unwrap_err();
	assert_eq!(err.kind, ErrorKind::Unsupported);
	assert_eq!(
		catalog.get(Kind::Project, "nope").unwrap_err().kind,
		ErrorKind::UnknownTemplate
	);
}

#[test]
fn a_theme_template_asks_for_its_id_and_name_and_fills_below_files() {
	let manifest = "[template]\nformat = 1\nkind = \"theme\"\nid = \"t\"\nversion = 1\nname = \"T\"\n\n[[param]]\nid = \"dark\"\nkind = \"bool\"\ndefault = false\n";
	let t = Template::parse(vec![
		file("template.toml", manifest.as_bytes()),
		file(
			"files/theme.toml",
			b"[theme]\nid = \"{{theme.id}}\"\nname = \"{{theme.name}}\"\n",
		),
		file("files/dark.toml", b"# template: when dark\nx = 1\n"),
		file("files/assets/side.bmp", b"BM{{theme.id}}"),
		file("other/readme.txt", b"left alone"),
	])
	.unwrap();
	let ids: Vec<_> = t.all_params().into_iter().map(|p| p.id).collect();
	assert_eq!(ids, ["theme.id", "theme.name", "dark"]);
	let params = Params::resolve_text(
		&t,
		&[
			("theme.id".into(), "mine".into()),
			("theme.name".into(), "Mine".into()),
		],
	)
	.unwrap();
	let files = fill_files(&t, &params, "files/").unwrap();
	let by_path: BTreeMap<_, _> = files.iter().map(|f| (f.path.as_str(), &f.bytes)).collect();
	assert_eq!(
		by_path.keys().copied().collect::<Vec<_>>(),
		["assets/side.bmp", "theme.toml"],
		"a false `when` leaves a file out, and only files/ is read"
	);
	assert_eq!(
		by_path["theme.toml"].as_slice(),
		b"[theme]\nid = \"mine\"\nname = \"Mine\"\n"
	);
	assert_eq!(
		by_path["assets/side.bmp"].as_slice(),
		b"BM{{theme.id}}",
		"binary is copied"
	);
	assert!(
		Params::resolve_text(&t, &[]).is_err(),
		"the theme id has no default"
	);
}

#[test]
fn a_page_template_can_use_values_from_the_project() {
	let manifest =
		"[template]\nformat = 1\nkind = \"page\"\nid = \"p\"\nversion = 1\nname = \"P\"\n";
	let t = Template::parse(vec![
		file("template.toml", manifest.as_bytes()),
		file("step.json", b"{\"title\": \"{{product.name}}\"}"),
	])
	.unwrap();
	let params = Params::resolve_text(&t, &[])
		.unwrap()
		.with_context("product.name", Value::Text("Demo".into()));
	let files = fill_files(&t, &params, "").unwrap();
	assert_eq!(files[0].bytes.as_slice(), b"{\"title\": \"Demo\"}");
	assert!(fill_files(&t, &Params::resolve_text(&t, &[]).unwrap(), "").is_err());
}

#[test]
fn the_bundled_theme_templates_are_listed_and_each_fills_to_a_theme_with_the_given_id_and_name() {
	let catalog = Catalog::bundled();
	assert!(catalog.problems().is_empty(), "{:?}", catalog.problems());
	let themes: Vec<_> = catalog
		.list()
		.iter()
		.filter(|t| t.kind == Kind::Theme)
		.collect();
	let ids: Vec<_> = themes.iter().map(|t| t.id.as_str()).collect();
	assert_eq!(ids, ["classic-wizard", "dos-blue", "modern", "neutral"]);
	for theme in themes {
		assert!(
			!theme.name.is_empty() && !theme.description.is_empty(),
			"{}",
			theme.id
		);
		let params = Params::resolve_text(
			theme,
			&[
				("theme.id".into(), "my-look".into()),
				("theme.name".into(), "My look".into()),
			],
		)
		.unwrap();
		let files = fill_files(theme, &params, "files/").unwrap();
		let manifest = files.iter().find(|f| f.path == "theme.toml").unwrap();
		let text = String::from_utf8(manifest.bytes.clone()).unwrap();
		assert!(
			text.contains("id        = \"my-look\""),
			"{}: {text}",
			theme.id
		);
		assert!(
			text.contains("name      = \"My look\""),
			"{}: {text}",
			theme.id
		);
		assert!(
			files.iter().any(|f| f.path.starts_with("layouts/")),
			"{}",
			theme.id
		);
		assert!(
			Params::resolve_text(theme, &[]).is_err(),
			"{} needs an id and a name",
			theme.id
		);
	}
}
