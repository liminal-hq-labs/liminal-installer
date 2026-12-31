// Generated from `li-model`'s node schema by the protocol bindings test. Do not edit.

import type { NodeSchema } from './NodeSchema';

export const NODE_SCHEMA: NodeSchema = {
	"kinds": [
		{
			"kind": "window",
			"help": "A titled window, as the classic setup looks draw one.",
			"accepts": [
				"stack",
				"grid",
				"text",
				"image",
				"billboard",
				"meter",
				"slot",
				"button",
				"checklist",
				"radio",
				"field",
				"path",
				"progress",
				"custom"
			],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "title",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The title bar text."
				},
				{
					"name": "icon",
					"type": "art",
					"values": [],
					"renderers": [],
					"help": "A title-bar icon."
				},
				{
					"name": "caption",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "A line of text under the window."
				},
				{
					"name": "border",
					"type": "enum",
					"values": [
						"double",
						"rounded",
						"single"
					],
					"renderers": [],
					"help": "The frame style."
				},
				{
					"name": "style",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The look to draw this page in, such as `win11`."
				}
			]
		},
		{
			"kind": "backdrop",
			"help": "Fills the screen behind a dialog, as in the classic setup look.",
			"accepts": [
				"dialog",
				"window",
				"stack",
				"grid",
				"text",
				"image",
				"billboard",
				"meter",
				"slot",
				"button",
				"checklist",
				"radio",
				"field",
				"path",
				"progress",
				"custom"
			],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "title",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The wordmark."
				},
				{
					"name": "subtitle",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The wordmark's second line."
				},
				{
					"name": "credit",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The credit line."
				},
				{
					"name": "width",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "In a stage, the width in pixels of the area a web window's page fills."
				},
				{
					"name": "height",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "In a stage, the height in pixels of the area a web window's page fills."
				},
				{
					"name": "taskbar",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The taskbar label of a classic look."
				},
				{
					"name": "fill",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The DOS fill character."
				},
				{
					"name": "charset",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The character set of a text-mode look."
				},
				{
					"name": "style",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The look to draw this page in, such as `win11`."
				}
			]
		},
		{
			"kind": "dialog",
			"help": "A bordered dialog in the middle of the screen.",
			"accepts": [
				"stack",
				"grid",
				"text",
				"image",
				"billboard",
				"meter",
				"slot",
				"button",
				"checklist",
				"radio",
				"field",
				"path",
				"progress",
				"custom"
			],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "title",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The title shown in the border."
				},
				{
					"name": "border",
					"type": "enum",
					"values": [
						"double",
						"rounded",
						"single"
					],
					"renderers": [],
					"help": "The border style."
				},
				{
					"name": "shadow",
					"type": "bool",
					"values": [],
					"renderers": [],
					"help": "Draw a drop shadow."
				},
				{
					"name": "width",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The width in cells or pixels."
				},
				{
					"name": "style",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The look to draw this page in, such as `win11`."
				}
			]
		},
		{
			"kind": "stack",
			"help": "Children in a row or a column.",
			"accepts": [
				"stack",
				"grid",
				"text",
				"image",
				"billboard",
				"meter",
				"slot",
				"button",
				"checklist",
				"radio",
				"field",
				"path",
				"progress",
				"custom"
			],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "direction",
					"type": "enum",
					"values": [
						"column",
						"row",
						"vertical",
						"horizontal"
					],
					"renderers": [],
					"help": "Whether children run down or across."
				},
				{
					"name": "gap",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The space between children."
				},
				{
					"name": "align",
					"type": "enum",
					"values": [
						"start",
						"centre",
						"end"
					],
					"renderers": [],
					"help": "Where children sit along the main axis."
				},
				{
					"name": "group",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "A name that groups related stacks."
				}
			]
		},
		{
			"kind": "grid",
			"help": "Children in cells.",
			"accepts": [
				"stack",
				"grid",
				"text",
				"image",
				"billboard",
				"meter",
				"slot",
				"button",
				"checklist",
				"radio",
				"field",
				"path",
				"progress",
				"custom"
			],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "columns",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The number of columns (default 2)."
				},
				{
					"name": "gap",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The space between cells."
				}
			]
		},
		{
			"kind": "text",
			"help": "A line or a paragraph of text.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "text",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The words, which may hold `{placeholders}`."
				},
				{
					"name": "role",
					"type": "enum",
					"values": [
						"heading",
						"body",
						"caption",
						"error",
						"document",
						"summary",
						"title",
						"subtitle",
						"note",
						"step-item",
						"task"
					],
					"renderers": [],
					"help": "What the text is for, which decides how it is drawn."
				},
				{
					"name": "state",
					"type": "enum",
					"values": [
						"done",
						"current",
						"todo"
					],
					"renderers": [],
					"help": "The state of a step item."
				},
				{
					"name": "key",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The key a hint-bar entry names."
				},
				{
					"name": "source",
					"type": "asset",
					"values": [],
					"renderers": [],
					"help": "A project file shown as scrolling text."
				},
				{
					"name": "scroll",
					"type": "bool",
					"values": [],
					"renderers": [],
					"help": "Let a long text scroll."
				},
				{
					"name": "lines",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The height of scrolling text in lines (default 8)."
				},
				{
					"name": "icon",
					"type": "art",
					"values": [],
					"renderers": [],
					"help": "A small picture beside the text."
				},
				{
					"name": "align",
					"type": "enum",
					"values": [
						"left",
						"centre",
						"right"
					],
					"renderers": [],
					"help": "Horizontal alignment."
				}
			]
		},
		{
			"kind": "image",
			"help": "Pixel or vector art, drawn as inline SVG.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "art",
					"type": "art",
					"values": [],
					"renderers": [],
					"help": "The picture."
				},
				{
					"name": "panel",
					"type": "colour",
					"values": [],
					"renderers": [],
					"help": "The colour of the side panel behind the art."
				},
				{
					"name": "ground",
					"type": "colour",
					"values": [],
					"renderers": [],
					"help": "The colour of the ground under the art."
				},
				{
					"name": "alt",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "A text alternative for the picture."
				},
				{
					"name": "source",
					"type": "asset",
					"values": [],
					"renderers": [],
					"help": "A picture file in the project."
				},
				{
					"name": "variant",
					"type": "enum",
					"values": [
						"hero"
					],
					"renderers": [],
					"help": "A `hero` image is a wide banner card."
				}
			]
		},
		{
			"kind": "billboard",
			"help": "Slides that rotate while files copy.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "captions",
					"type": "list",
					"values": [],
					"renderers": [],
					"help": "Slides as `{title, text, art}`, shown in turn."
				},
				{
					"name": "slides",
					"type": "list",
					"values": [],
					"renderers": [],
					"help": "Theme assets shown as slides."
				},
				{
					"name": "items",
					"type": "items",
					"values": [],
					"renderers": [],
					"help": "Text slides."
				},
				{
					"name": "interval_seconds",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "Seconds each slide stays."
				},
				{
					"name": "bind",
					"type": "bind",
					"values": [],
					"renderers": [],
					"help": "The state that holds the index shown."
				}
			]
		},
		{
			"kind": "meter",
			"help": "A live gauge fed by the engine.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "source",
					"type": "enum",
					"values": [
						"file",
						"total",
						"free_space"
					],
					"renderers": [],
					"help": "What it measures: the file being copied, the whole package or free space after the install."
				},
				{
					"name": "meter",
					"type": "enum",
					"values": [
						"file",
						"total",
						"free_space"
					],
					"renderers": [],
					"help": "An older spelling of `source`."
				},
				{
					"name": "caption",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "A line of text with the gauge."
				},
				{
					"name": "low_below",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The fraction of the drive under which free space is Low (default 0.05)."
				},
				{
					"name": "warn_label",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "The word shown when space is low (default Low)."
				},
				{
					"name": "place",
					"type": "enum",
					"values": [
						"backdrop",
						"dialog"
					],
					"renderers": [],
					"help": "Where it is drawn: on the backdrop (the default in a stage) or inline in the page."
				},
				{
					"name": "width",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The width of the gauge."
				},
				{
					"name": "bind",
					"type": "bind",
					"values": [],
					"renderers": [],
					"help": "The engine value it shows, `engine.meter.<source>`."
				}
			]
		},
		{
			"kind": "slot",
			"help": "In a theme's stage only: where the page's layout goes.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": []
		},
		{
			"kind": "button",
			"help": "A button.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "action",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "What it does: `next`, `back`, `cancel`, `commit`, `finish` or `skip`."
				},
				{
					"name": "default",
					"type": "bool",
					"values": [],
					"renderers": [],
					"help": "The button Enter chooses."
				},
				{
					"name": "hotkey",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The access key, underlined (classic) or coloured (DOS)."
				},
				{
					"name": "browse",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The label of a Browse button."
				},
				{
					"name": "enabled_when",
					"type": "condition",
					"values": [],
					"renderers": [],
					"help": "A condition; the button is disabled until it holds."
				},
				{
					"name": "variant",
					"type": "enum",
					"values": [
						"link"
					],
					"renderers": [],
					"help": "A `link` button draws as a hyperlink."
				}
			]
		},
		{
			"kind": "checklist",
			"help": "A list of items to tick.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "items",
					"type": "items",
					"values": [],
					"renderers": [],
					"help": "Inline entries `{id, label, description, required, checked, badges}`, or the name of a list such as `components`."
				},
				{
					"name": "options",
					"type": "items",
					"values": [],
					"renderers": [],
					"help": "A name for `items`."
				},
				{
					"name": "cards",
					"type": "bool",
					"values": [],
					"renderers": [],
					"help": "Draw each item as a card."
				},
				{
					"name": "sunken",
					"type": "bool",
					"values": [],
					"renderers": [],
					"help": "Draw the list sunken."
				},
				{
					"name": "control",
					"type": "enum",
					"values": [
						"checkbox",
						"toggle"
					],
					"renderers": [],
					"help": "A `toggle` draws each item as a switch, for optional components."
				},
				{
					"name": "bind",
					"type": "bind",
					"values": [],
					"renderers": [],
					"help": "The state that holds the ticked ids."
				}
			]
		},
		{
			"kind": "radio",
			"help": "A group of choices, one of which is chosen.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "options",
					"type": "items",
					"values": [],
					"renderers": [],
					"help": "Inline entries `{id, label, description, required, checked, badges}`, or the name of a list such as `components`."
				},
				{
					"name": "items",
					"type": "items",
					"values": [],
					"renderers": [],
					"help": "A name for `options`."
				},
				{
					"name": "cards",
					"type": "bool",
					"values": [],
					"renderers": [],
					"help": "Draw each option as a card."
				},
				{
					"name": "sunken",
					"type": "bool",
					"values": [],
					"renderers": [],
					"help": "Draw the group sunken."
				},
				{
					"name": "default",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The id chosen at first."
				},
				{
					"name": "bind",
					"type": "bind",
					"values": [],
					"renderers": [],
					"help": "The state that holds the chosen id."
				}
			]
		},
		{
			"kind": "field",
			"help": "A line of text the person types.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "default",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The text at first."
				},
				{
					"name": "width",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The width of the field."
				},
				{
					"name": "placeholder",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "Faint text shown while the field is empty."
				},
				{
					"name": "bind",
					"type": "bind",
					"values": [],
					"renderers": [],
					"help": "The state that holds the text."
				}
			]
		},
		{
			"kind": "path",
			"help": "A folder or file path with a Browse button.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "mode",
					"type": "enum",
					"values": [
						"directory",
						"file"
					],
					"renderers": [],
					"help": "What it picks."
				},
				{
					"name": "browse",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The label of the Browse button."
				},
				{
					"name": "hotkey",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "The access key of the Browse button."
				},
				{
					"name": "width",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The width of the field."
				},
				{
					"name": "placeholder",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "Faint text shown while the field is empty."
				},
				{
					"name": "bind",
					"type": "bind",
					"values": [],
					"renderers": [],
					"help": "The state that holds the path."
				}
			]
		},
		{
			"kind": "progress",
			"help": "A progress bar, or the steps list `role = \"steps\"`.",
			"accepts": [],
			"renderers": [],
			"open_properties": false,
			"props": [
				{
					"name": "role",
					"type": "enum",
					"values": [
						"steps"
					],
					"renderers": [],
					"help": "`steps` draws \"Step n of m\" with a block bar."
				},
				{
					"name": "value",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The current step."
				},
				{
					"name": "max",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The number of steps."
				},
				{
					"name": "text",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "On the DOS artboard, the text of the side column."
				},
				{
					"name": "caption",
					"type": "placeholder-text",
					"values": [],
					"renderers": [],
					"help": "A line of text with the bar."
				},
				{
					"name": "source",
					"type": "text",
					"values": [],
					"renderers": [],
					"help": "What the bar measures."
				},
				{
					"name": "width",
					"type": "number",
					"values": [],
					"renderers": [],
					"help": "The width of the bar."
				},
				{
					"name": "bind",
					"type": "bind",
					"values": [],
					"renderers": [],
					"help": "The engine value it shows."
				},
				{
					"name": "art",
					"type": "art",
					"values": [],
					"renderers": [],
					"help": "A picture that moves along under the bar as it fills. Drawn by the web and canvas runners."
				}
			]
		},
		{
			"kind": "custom",
			"help": "Theme-drawn content such as a game. Other renderers skip it.",
			"accepts": [],
			"renderers": [
				"web",
				"canvas"
			],
			"open_properties": true,
			"props": []
		}
	],
	"common": [
		{
			"name": "label",
			"type": "text",
			"values": [],
			"renderers": [],
			"help": "The accessible name of the node; a control needs one."
		},
		{
			"name": "region",
			"type": "enum",
			"values": [
				"side",
				"footer",
				"hints",
				"status"
			],
			"renderers": [],
			"help": "Where a child of a dialog, window or backdrop sits: art beside the content, the button row, a key-hint bar or the status meters."
		},
		{
			"name": "show_on",
			"type": "list",
			"values": [],
			"renderers": [],
			"help": "In a theme's stage: step ids or step types the node is drawn on."
		},
		{
			"name": "hide_on",
			"type": "list",
			"values": [],
			"renderers": [],
			"help": "In a theme's stage: step ids or step types the node is left out of."
		},
		{
			"name": "name",
			"type": "text",
			"values": [],
			"renderers": [],
			"help": "An alternative to `label` for the accessible name."
		},
		{
			"name": "id",
			"type": "text",
			"values": [],
			"renderers": [],
			"help": "An identifier for the node."
		}
	]
} as NodeSchema;
