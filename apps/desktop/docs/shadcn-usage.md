# shadcn/ui Component Usage

This document tracks which shadcn/ui components are actively used in the desktop application and which are installed but available for future use.

## Currently Used Components

These components are actively used across the application after the shadcn/ui migration:

| Component | Usage |
|-----------|-------|
| `Button` | Throughout all pages |
| `Card` | Throughout all pages |
| `Input` | Forms throughout |
| `Label` | Forms throughout |
| `Select` | RouteTopologySection, SettingsPage, other pages |
| `Switch` | SettingsPage |
| `Dialog` | Create/edit dialogs |
| `AlertDialog` | Delete confirmations |
| `Badge` | Status indicators |
| `Table` | CostPage |
| `Tabs` | ChannelPage |
| `Sheet` | ChannelDetailDrawer |
| `Checkbox` | SettingsPage |

## Installed but Not Currently Used

These components are installed and ready for use but are not required by the current feature set. They can be adopted incrementally as needed:

| Component | Potential Use |
|-----------|---------------|
| `DropdownMenu` | Context menus, action menus |
| `Skeleton` | Loading states and placeholders |
| `Textarea` | Multi-line text inputs |
| `Tooltip` | Helper text and info hints |
| `Form` | Complex form validation with react-hook-form |

## Notes

- All components follow the shadcn/ui design token system using CSS variables for theming.
- Components support both light and dark modes via the `dark` class on the root element.
- New components can be added via `npx shadcn@latest add <component-name>`.
