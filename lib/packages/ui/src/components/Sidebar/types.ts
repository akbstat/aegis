import type { ComponentType, ReactNode } from 'react';

export interface SubMenuItem {
  link: string;
  title: string;
  icon: ComponentType;
}

export interface MenuItem extends SubMenuItem {
  subMenu?: SubMenuItem[];
  /**
   * Whether the entry's row navigates to its link.
   *
   * An entry that has a submenu toggles that submenu when its row is
   * clicked, so a plain group opens by clicking its title. An entry that
   * is both a group and a link — a section whose own page is worth
   * opening — sets this: the row navigates, and a chevron beside it
   * expands the children.
   */
  navigates?: boolean;
}

export interface SidebarProps {
  title: string;
  /** Rendered next to the title in the header row — a chip, a badge,
   *  anything the caller wants beside the title. Only shown while the
   *  sidebar is expanded, alongside the title itself. */
  titleAdornment?: ReactNode;
  menu: MenuItem[];
  open: boolean;
  onToggle: () => void;
  onNavigate?: (link: string) => void;
  footer?: ReactNode;
  width?: number;
  collapsedWidth?: number;
  /** The accessible name of the control that expands a section's
   *  children. `{title}` is replaced by the section's own title. */
  expandLabel: string;
  /** The accessible name of the control that collapses a section's
   *  children. `{title}` is replaced by the section's own title. */
  collapseLabel: string;
}
