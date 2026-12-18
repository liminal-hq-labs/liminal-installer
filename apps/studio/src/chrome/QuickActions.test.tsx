// @vitest-environment happy-dom
// Tests that the title bar's quick actions follow the command table and dispatch like the menus.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { loadLocale } from '../i18n/loadCatalogue';
import { QuickActions } from './QuickActions';
import { QUICK_ACTIONS, initialMenuState, isEnabled, quickActions } from './menuModel';

afterEach(async () => {
	cleanup();
	await loadLocale('', true, document.createElement('html'));
});

const open = { ...initialMenuState, hasProject: true, canUndo: true, scriptDirty: true };

describe('quick actions', () => {
	it('are Undo, Redo, Save and Open, in that order', () => {
		render(<QuickActions state={open} onAction={vi.fn()} />);
		expect(screen.getAllByRole('button').map((b) => b.getAttribute('aria-label'))).toEqual([
			'Undo',
			'Redo',
			'Save',
			'Open project',
		]);
		expect(screen.getByRole('toolbar', { name: 'Quick actions' })).toBeTruthy();
	});

	it('are disabled exactly when the menu command is', () => {
		for (const state of [
			initialMenuState,
			open,
			{ ...open, canRedo: true, scriptDirty: false },
			{ ...initialMenuState, canUndo: true },
		]) {
			cleanup();
			render(<QuickActions state={state} onAction={vi.fn()} />);
			for (const id of QUICK_ACTIONS) {
				const button = document.querySelector<HTMLButtonElement>(`[data-action="${id}"]`)!;
				expect(button.disabled).toBe(!isEnabled(id, state));
			}
		}
		expect(quickActions(initialMenuState).map((a) => a.disabled)).toEqual([
			true,
			true,
			true,
			false,
		]);
	});

	it('dispatch the command id on click, and not when disabled', () => {
		const onAction = vi.fn();
		render(<QuickActions state={open} onAction={onAction} />);
		fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
		fireEvent.click(screen.getByRole('button', { name: 'Redo' }));
		fireEvent.click(screen.getByRole('button', { name: 'Open project' }));
		expect(onAction.mock.calls).toEqual([['edit.undo'], ['file.open']]);
	});

	it('show the label and shortcut in the tooltip', () => {
		render(<QuickActions state={open} onAction={vi.fn()} />);
		expect(screen.getByRole('button', { name: 'Undo' }).title).toBe('Undo (Ctrl+Z)');
		expect(screen.getByRole('button', { name: 'Save' }).title).toBe('Save (Ctrl+S)');
	});

	it('have no literal text in the pseudo-locale', async () => {
		await loadLocale('?locale=en-XA', true, document.createElement('html'));
		render(<QuickActions state={open} onAction={vi.fn()} />);
		for (const button of screen.getAllByRole('button')) {
			expect(button.getAttribute('aria-label')).toMatch(/^\[/);
			expect(button.title).toMatch(/^\[/);
		}
	});
});
