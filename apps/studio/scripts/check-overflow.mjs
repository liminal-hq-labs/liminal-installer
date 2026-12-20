// Drives the Studio in a browser, with the desktop chrome drawn, and checks that no screen or child window can scroll the window surface.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// For each screen it scrolls `main` to the bottom, scrolls the last heading into view and presses Tab many times. After each step the
// title bar must still sit at the top, the surface must not have scrolled and must not hold more than it shows. The child windows
// (New project, Preferences, Shortcuts, Connect an agent, a confirmation) get the same, and their buttons must be on screen.
//
// Needs a dev server (`bun run dev` in apps/studio) and Playwright, which the repository does not depend on:
//   PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core/index.mjs CHROMIUM_PATH=/path/to/chrome \
//     node scripts/check-overflow.mjs [--url http://localhost:1420] [--size 1280x800] [--shots DIR]
// Exits 1 when a check fails.
//

import { mkdirSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const args = process.argv.slice(2);
const option = (name, fallback) => {
	const at = args.indexOf(`--${name}`);
	return at >= 0 && args[at + 1] ? args[at + 1] : fallback;
};
const base = option('url', 'http://localhost:1420').replace(/\/$/, '');
const [width, height] = option('size', '1280x800').split('x').map(Number);
const shots = option('shots', '');
const tabs = Number(option('tabs', '60'));

const { chromium } = await import(
	process.env.PLAYWRIGHT_CORE ? pathToFileURL(process.env.PLAYWRIGHT_CORE).href : 'playwright-core'
);

/** The sidebar entry for each screen, as the browser demo labels it. */
const SCREENS = [
	'Overview',
	'Flow',
	'Layouts',
	'Scripts',
	'Dry-run preview',
	'Tauri',
	'Media',
	'Themes',
	'Runtime',
	'Components',
];

/** Child windows: the same page with `?window=dialog` and a spec. */
const WINDOWS = [
	['new-project', { kind: 'new-project', title: 'New project' }],
	['preferences', { kind: 'preferences', title: 'Preferences' }],
	['shortcuts', { kind: 'shortcuts', title: 'Keyboard shortcuts' }],
	['agent', { kind: 'agent', title: 'Connect an agent' }],
	[
		'confirm',
		{
			kind: 'confirm',
			title: 'Liminal Installer Studio',
			message: 'Remove the media item "A long label that runs on" (media-item-with-a-long-id)?',
			detail: 'It leaves every layout that uses it. '.repeat(8),
			buttons: [
				{ id: 'remove', label: 'Remove', danger: true },
				{ id: 'cancel', label: 'Cancel' },
			],
		},
	],
];

/** Measured in the page: what the surface and the title bar are doing. */
const measure = () => {
	const surface = document.querySelector('[class*=chromeSurface]');
	const bar = document.querySelector('[class*=titleBar]');
	return {
		// Measured from the inside of the surface's border, where the title bar sits when nothing has scrolled.
		barTop: Math.round(
			bar.getBoundingClientRect().top - surface.getBoundingClientRect().top - surface.clientTop,
		),
		scrollTop: surface.scrollTop,
		scrollHeight: surface.scrollHeight,
		clientHeight: surface.clientHeight,
		pageScroll: document.documentElement.scrollTop + document.body.scrollTop,
	};
};

const problems = [];
const rows = [];

/** Records one step; a step fails when the window moved or holds more than it shows. */
async function check(page, area, step) {
	const m = await page.evaluate(measure);
	const bad =
		m.barTop !== 0 || m.scrollTop !== 0 || m.pageScroll !== 0 || m.scrollHeight !== m.clientHeight;
	rows.push({ area, step, ...m, ok: !bad });
	if (bad) problems.push(`${area} / ${step}: ${JSON.stringify(m)}`);
}

async function scrollScreen(page, area) {
	await page.evaluate(() => {
		const main = document.querySelector('main');
		if (main) main.scrollTop = main.scrollHeight;
	});
	await check(page, area, 'main scrolled to the bottom');
	await page.evaluate(() => {
		const heads = [...document.querySelectorAll('main h1, main h2, main h3')];
		heads.at(-1)?.scrollIntoView();
	});
	await check(page, area, 'last heading scrollIntoView');
	await page.evaluate(() => {
		for (const element of document.querySelectorAll('*')) element.scrollIntoView?.();
	});
	await check(page, area, 'every element scrollIntoView');
	await page.evaluate(() => document.querySelector('main')?.focus?.());
	for (let i = 0; i < tabs; i += 1) await page.keyboard.press('Tab');
	await check(page, area, `${tabs} Tab presses`);
}

const browser = await chromium.launch({
	...(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {}),
});
const page = await browser.newPage({ viewport: { width, height } });
if (shots) mkdirSync(shots, { recursive: true });
const shoot = async (name) => {
	if (shots) await page.screenshot({ path: `${shots}/${name}.png` });
};

await page.goto(`${base}/?chrome`);
await page.waitForSelector('[class*=chromeSurface] main');
for (const name of SCREENS) {
	await page.getByRole('link', { name, exact: true }).click();
	await page.waitForTimeout(500);
	await scrollScreen(page, name);
	await page.evaluate(() => {
		const main = document.querySelector('main');
		if (main) main.scrollTop = 0;
	});
	await shoot(`screen-${name.toLowerCase().replace(/[^a-z]+/g, '-')}`);
}

for (const [name, spec] of WINDOWS) {
	await page.goto(
		`${base}/?chrome&window=dialog&id=x&spec=${encodeURIComponent(JSON.stringify(spec))}`,
	);
	await page.waitForSelector('[class*=chromeSurface]');
	await page.waitForTimeout(800);
	await check(page, `window ${name}`, 'opened');
	await page.evaluate(() => {
		for (const element of document.querySelectorAll('*')) element.scrollIntoView?.();
	});
	await check(page, `window ${name}`, 'every element scrollIntoView');
	for (let i = 0; i < tabs; i += 1) await page.keyboard.press('Tab');
	await check(page, `window ${name}`, `${tabs} Tab presses`);
	// The buttons stay on screen with room under them, wherever the body is scrolled.
	const buttons = await page.evaluate(() => {
		const actions = document.querySelector('[class*=dlgActions]');
		if (!actions) return null;
		const last = [...actions.querySelectorAll('button')].at(-1).getBoundingClientRect();
		return { gap: Math.round(innerHeight - last.bottom - 1), top: Math.round(last.top) };
	});
	if (buttons) {
		const ok = buttons.gap >= 8 && buttons.top >= 0;
		rows.push({ area: `window ${name}`, step: 'footer buttons', ...buttons, ok });
		if (!ok) problems.push(`window ${name} / footer buttons: ${JSON.stringify(buttons)}`);
	}
	await shoot(`window-${name}`);
}

await browser.close();
console.log(`${width}x${height}`);
for (const row of rows) console.log(`${row.ok ? 'ok  ' : 'FAIL'} ${row.area} / ${row.step}`);
if (problems.length > 0) {
	console.error(`\n${problems.length} problem(s):\n${problems.join('\n')}`);
	process.exit(1);
}
console.log(`\n${rows.length} checks passed`);
