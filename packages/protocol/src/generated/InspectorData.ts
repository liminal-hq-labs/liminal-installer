// Generated from `li-studio`'s inspector tables by the protocol bindings test. Do not edit.

import type { ArtPreset } from './ArtPreset';
import type { PlaceholderInfo } from './PlaceholderInfo';
import type { Swatch } from './Swatch';

export const ART_PRESETS: ArtPreset[] = [
	{
		"id": "computer",
		"name": "A computer",
		"art": {
			"height": 14,
			"rects": [
				[
					1,
					1,
					10,
					7,
					"#c0c0c0"
				],
				[
					2,
					2,
					8,
					5,
					"#0000aa"
				],
				[
					3,
					3,
					6,
					1,
					"#ffffff"
				],
				[
					4,
					9,
					4,
					1,
					"#808080"
				],
				[
					2,
					10,
					8,
					2,
					"#c0c0c0"
				]
			],
			"scale": 8,
			"width": 12
		}
	},
	{
		"id": "disk",
		"name": "A floppy disk",
		"art": {
			"height": 12,
			"rects": [
				[
					1,
					1,
					10,
					10,
					"#000000"
				],
				[
					2,
					1,
					8,
					4,
					"#c0c0c0"
				],
				[
					3,
					2,
					2,
					2,
					"#000000"
				],
				[
					2,
					7,
					8,
					4,
					"#ffffff"
				],
				[
					3,
					8,
					6,
					1,
					"#808080"
				]
			],
			"scale": 8,
			"width": 12
		}
	},
	{
		"id": "folder",
		"name": "A folder",
		"art": {
			"height": 10,
			"rects": [
				[
					1,
					2,
					5,
					2,
					"#ffff55"
				],
				[
					1,
					3,
					10,
					6,
					"#ffff55"
				],
				[
					1,
					5,
					10,
					1,
					"#aa5500"
				],
				[
					1,
					8,
					10,
					1,
					"#aa5500"
				]
			],
			"scale": 8,
			"width": 12
		}
	},
	{
		"id": "tick",
		"name": "A tick",
		"art": {
			"height": 10,
			"rects": [
				[
					1,
					5,
					2,
					2,
					"#00aa00"
				],
				[
					3,
					6,
					2,
					2,
					"#00aa00"
				],
				[
					5,
					4,
					2,
					2,
					"#00aa00"
				],
				[
					7,
					2,
					2,
					2,
					"#00aa00"
				]
			],
			"scale": 8,
			"width": 10
		}
	}
] as ArtPreset[];

export const PLACEHOLDERS: PlaceholderInfo[] = [
	{
		"name": "product.id",
		"help": "The product's identifier."
	},
	{
		"name": "product.name",
		"help": "The product's name."
	},
	{
		"name": "product.publisher",
		"help": "The publisher's name."
	},
	{
		"name": "product.version",
		"help": "The product's version."
	},
	{
		"name": "target.id",
		"help": "The target being installed for."
	},
	{
		"name": "target.renderer",
		"help": "The renderer of that target."
	},
	{
		"name": "target.os",
		"help": "The target's operating system."
	},
	{
		"name": "target.arch",
		"help": "The target's architecture."
	},
	{
		"name": "install.path",
		"help": "The folder it installs to."
	},
	{
		"name": "install.size",
		"help": "The space the chosen components take."
	},
	{
		"name": "system.free_space",
		"help": "The free space on the drive."
	},
	{
		"name": "system.free_space_after",
		"help": "The free space left after the install."
	},
	{
		"name": "progress.file",
		"help": "The file being copied right now."
	},
	{
		"name": "progress.percent",
		"help": "The percentage done."
	},
	{
		"name": "plan.summary",
		"help": "A one-line summary of the plan."
	},
	{
		"name": "sound.detected",
		"help": "The sound card the machine reported."
	},
	{
		"name": "feed.latest",
		"help": "The newest version in the update feed."
	},
	{
		"name": "receipt.installed",
		"help": "The version installed now."
	},
	{
		"name": "feed.notes",
		"help": "The update's release notes."
	},
	{
		"name": "validate.problems",
		"help": "The problems a page's script found."
	}
] as PlaceholderInfo[];

export const VGA_SWATCHES: Swatch[] = [
	{
		"name": "Black",
		"hex": "#000000"
	},
	{
		"name": "Blue",
		"hex": "#0000aa"
	},
	{
		"name": "Green",
		"hex": "#00aa00"
	},
	{
		"name": "Cyan",
		"hex": "#00aaaa"
	},
	{
		"name": "Red",
		"hex": "#aa0000"
	},
	{
		"name": "Magenta",
		"hex": "#aa00aa"
	},
	{
		"name": "Brown",
		"hex": "#aa5500"
	},
	{
		"name": "Light grey",
		"hex": "#aaaaaa"
	},
	{
		"name": "Dark grey",
		"hex": "#555555"
	},
	{
		"name": "Light blue",
		"hex": "#5555ff"
	},
	{
		"name": "Light green",
		"hex": "#55ff55"
	},
	{
		"name": "Light cyan",
		"hex": "#55ffff"
	},
	{
		"name": "Light red",
		"hex": "#ff5555"
	},
	{
		"name": "Light magenta",
		"hex": "#ff55ff"
	},
	{
		"name": "Yellow",
		"hex": "#ffff55"
	},
	{
		"name": "White",
		"hex": "#ffffff"
	}
] as Swatch[];

export const GENERAL_SWATCHES: Swatch[] = [
	{
		"name": "White",
		"hex": "#ffffff"
	},
	{
		"name": "Silver",
		"hex": "#c0c0c0"
	},
	{
		"name": "Grey",
		"hex": "#808080"
	},
	{
		"name": "Charcoal",
		"hex": "#323130"
	},
	{
		"name": "Black",
		"hex": "#000000"
	},
	{
		"name": "Navy",
		"hex": "#000080"
	},
	{
		"name": "Teal",
		"hex": "#008080"
	},
	{
		"name": "Blue",
		"hex": "#0078d4"
	},
	{
		"name": "Green",
		"hex": "#107c10"
	},
	{
		"name": "Amber",
		"hex": "#ffb900"
	},
	{
		"name": "Red",
		"hex": "#c42b1c"
	},
	{
		"name": "Purple",
		"hex": "#744da9"
	}
] as Swatch[];
