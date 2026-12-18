// Runs before every test file: lets work a test left pending finish while its environment is still there.
//
// The tests do not unmount the React trees they start, so a debounced check, an animation frame or a
// promise from the last test of a file can fire after the environment is torn down. React then reads
// `window`, which is gone, and CI fails at random with "window is not defined" in a file that passed.
// Waiting a moment at the end of each file lets that work finish; the longest wait in the code is the
// condition box's 120 ms.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { afterAll } from 'vitest';

afterAll(async () => {
	await new Promise((resolve) => setTimeout(resolve, 250));
});
