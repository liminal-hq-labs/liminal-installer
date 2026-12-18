// A place to drop files. The shell reports a drop with the paths and the point it landed on, so the zone checks the point
// against its own box; a browser's own drop event is used where the shell does not take it over.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useRef, useState, type DragEvent, type ReactNode } from 'react';
import { useStudio } from '../app/StudioContext';
import { cx } from '../ui/cx';
import styles from './DropZone.module.css';

export interface DropZoneProps {
	disabled?: boolean;
	children: ReactNode;
	/** The zone's accessible description; the pickers beside it stay the way to do it by keyboard. */
	label: string;
	onDropped(paths: string[]): void;
}

export function DropZone({ disabled, children, label, onDropped }: DropZoneProps) {
	const studio = useStudio();
	const box = useRef<HTMLDivElement>(null);
	const [over, setOver] = useState(false);
	const latest = useRef(onDropped);
	latest.current = onDropped;

	useEffect(() => {
		if (disabled) return;
		let stop: (() => void) | null = null;
		let gone = false;
		void studio.api
			.onFilesDropped((paths, at) => {
				const rect = box.current?.getBoundingClientRect();
				if (!rect || paths.length === 0) return;
				if (at.x >= rect.left && at.x <= rect.right && at.y >= rect.top && at.y <= rect.bottom)
					latest.current(paths);
			})
			.then((unlisten) => {
				if (gone) unlisten();
				else stop = unlisten;
			})
			.catch(() => undefined);
		return () => {
			gone = true;
			stop?.();
		};
	}, [studio, disabled]);

	const hover = (e: DragEvent, on: boolean) => {
		if (disabled) return;
		e.preventDefault();
		setOver(on);
	};
	const drop = (e: DragEvent) => {
		hover(e, false);
		if (disabled) return;
		// A path is known only to the shell's event; a page's file has just a name.
		const paths = [...e.dataTransfer.files].map(
			(file) => (file as File & { path?: string }).path ?? file.name,
		);
		if (paths.length > 0) latest.current(paths);
	};
	return (
		<div
			ref={box}
			role="group"
			aria-label={label}
			className={cx(styles.zone, over && styles.over, disabled && styles.off)}
			onDragEnter={(e) => hover(e, true)}
			onDragOver={(e) => hover(e, true)}
			onDragLeave={(e) => hover(e, false)}
			onDrop={drop}
		>
			{children}
		</div>
	);
}
