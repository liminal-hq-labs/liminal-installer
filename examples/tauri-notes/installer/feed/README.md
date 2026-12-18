# Feed fixtures

`test-only-feed.key` and `test-only-feed.pub` are a throwaway Ed25519 key pair made for the tests and for trying the update path: `crates/li-runner/tests/signed_feed.rs` and `.github/actions/installer-action/test-sign-key.sh` pin the public half in a copy of this example and sign its feed with the secret half. The secret key is committed on purpose and protects nothing. Never use it for a real product, and never pin it in a project that ships. `keys/feed.pub` is the example's own placeholder pin.

`channels.toml` lists where the example's releases are announced.
