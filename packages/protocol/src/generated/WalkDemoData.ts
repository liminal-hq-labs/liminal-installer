// Generated from the engine's flow walker for Lt. Fizz by the protocol bindings test. Do not edit.

import type { FlowCompare } from './FlowCompare';
import type { FlowWalk } from './FlowWalk';

export const WALK_DEMO: { walks: FlowWalk[]; compares: FlowCompare[] } = {
	"compares": [
		{
			"flow": "install",
			"steps": [
				"welcome",
				"licence",
				"folder",
				"components",
				"sound-card",
				"ready",
				"copying",
				"done"
			],
			"targets": [
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "dos-x86:tui-retro"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "win16-x86:win16"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "skipped",
							"why": "target.renderer in ['tui-retro', 'win16']"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "skipped",
							"why": "target.renderer in ['tui-retro', 'win16']"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "skipped",
							"why": "target.renderer in ['tui-retro', 'win16']"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:web"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "skipped",
							"why": "target.renderer in ['tui-retro', 'win16']"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "linux-x86_64:tui"
				}
			]
		},
		{
			"flow": "launch",
			"steps": [
				"check-feed",
				"has-update",
				"update-offer",
				"update",
				"start",
				"done"
			],
			"targets": [
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "dos-x86:tui-retro"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "win16-x86:win16"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:web"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "linux-x86_64:tui"
				}
			]
		},
		{
			"flow": "modify",
			"steps": [
				"components",
				"ready",
				"copying",
				"done"
			],
			"targets": [
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "dos-x86:tui-retro"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "win16-x86:win16"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:web"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "linux-x86_64:tui"
				}
			]
		},
		{
			"flow": "uninstall",
			"steps": [
				"confirm",
				"removing",
				"done"
			],
			"targets": [
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "dos-x86:tui-retro"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "win16-x86:win16"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:web"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "shown"
						}
					],
					"target": "linux-x86_64:tui"
				}
			]
		},
		{
			"flow": "update",
			"steps": [
				"check-feed",
				"has-update",
				"update-offer",
				"copying",
				"done",
				"up-to-date"
			],
			"targets": [
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						}
					],
					"target": "dos-x86:tui-retro"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						}
					],
					"target": "win16-x86:win16"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:win32-classic"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						}
					],
					"target": "windows-x86_64:web"
				},
				{
					"cells": [
						{
							"status": "shown"
						},
						{
							"status": "shown"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "not_reached"
						},
						{
							"status": "shown"
						}
					],
					"target": "linux-x86_64:tui"
				}
			]
		}
	],
	"walks": [
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"number": 5,
					"screen": "sound-card",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 6,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 7,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 8,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"number": 5,
					"screen": "sound-card",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 6,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 7,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 8,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"number": 5,
					"screen": "sound-card",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 6,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 7,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 8,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"number": 5,
					"screen": "sound-card",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 6,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 7,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 8,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"number": 5,
					"screen": "sound-card",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 6,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 7,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 8,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"number": 5,
					"screen": "sound-card",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 6,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 7,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 8,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "install",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "welcome",
					"kind": "page",
					"number": 1,
					"screen": "welcome",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "licence",
					"kind": "page",
					"number": 2,
					"screen": "licence",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "folder",
					"kind": "page",
					"number": 3,
					"screen": "folder",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "components",
					"kind": "page",
					"number": 4,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "sound-card",
					"kind": "page",
					"screen": "sound-card",
					"screen_missing": false,
					"skipped_because": "target.renderer in ['tui-retro', 'win16']",
					"taken": false
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 5,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 6,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 7,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 5,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 6,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 5,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 6,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 5,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 6,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 5,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 6,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 5,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 6,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 5,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 6,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "launch",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "start"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "start",
					"kind": "action",
					"number": 3,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "modify",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "components",
					"kind": "page",
					"number": 1,
					"screen": "components",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "ready",
					"kind": "page",
					"number": 2,
					"screen": "ready",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 3,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 4,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "uninstall",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "confirm",
					"kind": "page",
					"number": 1,
					"screen": "confirm-uninstall",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "removing",
					"kind": "commit",
					"number": 2,
					"screen": "removing",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 3,
					"screen": "done-uninstall",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 5,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "dos-x86:tui-retro"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "dos"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 5,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"sound",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "win16-x86:win16"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 5,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 5,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:win32-classic"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 5,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "windows-x86_64:web"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "windows"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "true"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "update-offer",
						"when": "state.update.available"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "update-offer",
					"kind": "page",
					"number": 3,
					"screen": "update-offer",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "copying",
					"kind": "commit",
					"number": 4,
					"screen": "copying",
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "done",
					"kind": "finish",
					"number": 5,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		},
		{
			"flow": "update",
			"problems": [],
			"scenario": {
				"components": [
					"game",
					"levels"
				],
				"state": {
					"update.available": "false"
				},
				"system": {},
				"target": "linux-x86_64:tui"
			},
			"steps": [
				{
					"id": "check-feed",
					"kind": "action",
					"number": 1,
					"screen_missing": false,
					"taken": true
				},
				{
					"branch_taken": {
						"next": "up-to-date"
					},
					"id": "has-update",
					"kind": "branch",
					"number": 2,
					"screen_missing": false,
					"taken": true
				},
				{
					"id": "up-to-date",
					"kind": "finish",
					"number": 3,
					"screen": "done",
					"screen_missing": false,
					"taken": true
				}
			],
			"system": {
				"arch": "x86_64",
				"free_space": "1073741824",
				"installed": "false",
				"os": "linux"
			}
		}
	]
} as {
	walks: FlowWalk[];
	compares: FlowCompare[];
};
