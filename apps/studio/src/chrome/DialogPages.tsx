// The content of the Studio's larger dialogs: Keyboard shortcuts, Connect an agent and New project.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useMemo, useState } from 'react';
import { t } from '../i18n/messages';
import { errorMessage } from '../lib/api';
import type { Host } from '../lib/host';
import type { Settings } from '../lib/settings';
import type { DialogResult } from './dialogWindow';
import { shortcutTable } from './menuModel';
import { NewProjectForm } from '../templates/NewProjectForm';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import chrome from './Chrome.module.css';

const message = errorMessage;

/** Every command that has a key, grouped by menu. */
export function ShortcutsBody() {
	const groups = useMemo(() => shortcutTable(), []);
	return (
		<div className={chrome.shortcuts}>
			{groups.map((g) => (
				<section key={g.menu} aria-label={g.menu}>
					<h2>{g.menu}</h2>
					<dl>
						{g.rows.map((r) => (
							<div key={r.id} className={chrome.shortcutRow}>
								<dt>{r.label}</dt>
								<dd>
									{r.keys.map((k) => (
										<kbd key={k}>{k}</kbd>
									))}
								</dd>
							</div>
						))}
					</dl>
				</section>
			))}
			<p className={cx(text.dim, text.small)}>{t('shortcuts.note')}</p>
		</div>
	);
}

/** The text of a client config that points an MCP client at the endpoint. */
export function clientConfig(url: string, token: string): string {
	return JSON.stringify(
		{
			mcpServers: {
				'liminal-installer-studio': {
					type: 'http',
					url,
					headers: { Authorization: `Bearer ${token}` },
				},
			},
		},
		null,
		2,
	);
}

/** Where the agent server listens, with the token on request and a sample client config. */
export function AgentBody({ host }: { host: Host }) {
	const [url, setUrl] = useState<string | null | undefined>(undefined);
	const [why, setWhy] = useState<string | null>(null);
	const [token, setToken] = useState<string | null>(null);
	const [note, setNote] = useState<{ text: string; error: boolean } | null>(null);
	useEffect(() => {
		let live = true;
		void host.agent().then(
			(a) => live && setUrl(a?.url ?? null),
			() => live && setUrl(null),
		);
		void host.agentError().then(
			(e) => live && setWhy(e),
			() => undefined,
		);
		return () => {
			live = false;
		};
	}, [host]);
	const say = (line: string, error = false) => setNote({ text: line, error });
	const fetchToken = async () => {
		const token = await host.agentToken();
		if (token === null) throw new Error(t('agent.serverOff'));
		return token;
	};
	const copy = (what: string, source: () => Promise<string>) => () => {
		setNote(null);
		source()
			.then((value) => host.copy(value))
			.then(
				() => say(t('agent.copied', { what })),
				(e) => say(message(e), true),
			);
	};
	if (url === undefined) return <p className={text.dim}>{t('agent.looking')}</p>;
	if (url === null) {
		return (
			<div className={chrome.agentConnect}>
				<p>{t('agent.notRunning')}</p>
				{why ? (
					<p className={text.err}>{t('agent.didNotStart', { why })}</p>
				) : (
					<p className={text.dim}>{t('agent.turnOn')}</p>
				)}
			</div>
		);
	}
	return (
		<div className={chrome.agentConnect}>
			<p>{t('agent.intro')}</p>
			<label className={ui.field}>
				<span>{t('agent.endpoint')}</span>
				<input type="text" readOnly value={url} onFocus={(e) => e.currentTarget.select()} />
			</label>
			<div className={chrome.row}>
				<button type="button" className={ui.btn} onClick={copy(t('agent.url'), async () => url)}>
					{t('agent.copyUrl')}
				</button>
				<button type="button" className={ui.btn} onClick={copy(t('agent.token'), fetchToken)}>
					{t('agent.copyToken')}
				</button>
				<button
					type="button"
					className={ui.btn}
					onClick={() => {
						if (token !== null) return setToken(null);
						setNote(null);
						fetchToken().then(setToken, (e) => say(message(e), true));
					}}
				>
					{token !== null ? t('agent.hideToken') : t('agent.showToken')}
				</button>
			</div>
			{token !== null ? <code className={cx(chrome.token, ui.token)}>{token}</code> : null}
			<h2>{t('agent.sampleHeading')}</h2>
			<p className={cx(text.dim, text.small)}>{t('agent.sampleNote')}</p>
			<pre className={chrome.snippet}>{clientConfig(url, 'YOUR_TOKEN')}</pre>
			<div className={chrome.row}>
				<button
					type="button"
					className={ui.btn}
					onClick={copy(t('agent.configuration'), async () =>
						clientConfig(url, await fetchToken()),
					)}
				>
					{t('agent.copyConfiguration')}
				</button>
			</div>
			<p role="status" className={note?.error ? text.err : text.dim}>
				{note?.text ?? ''}
			</p>
		</div>
	);
}

/** The New project window: the template gallery, the typed form for the one picked, its first page and its files. */
export function NewProjectBody({
	host,
	settings,
	onAnswer,
}: {
	host: Host;
	settings: Settings;
	onAnswer(result: DialogResult): void;
}) {
	return <NewProjectForm host={host} settings={settings} onAnswer={onAnswer} />;
}

/** The body for a kind of dialog that has more than a message. */
export function PageDialog({
	kind,
	host,
	settings,
	onAnswer,
}: {
	kind: 'shortcuts' | 'agent' | 'new-project';
	host: Host;
	settings: Settings;
	onAnswer(result: DialogResult): void;
}) {
	if (kind === 'shortcuts') return <ShortcutsBody />;
	if (kind === 'agent') return <AgentBody host={host} />;
	return <NewProjectBody host={host} settings={settings} onAnswer={onAnswer} />;
}
