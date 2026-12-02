import {
  Briefcase,
  Cloud,
  Code,
  Cross,
  Folder,
  Gamepad2,
  Globe,
  Heart,
  House,
  Landmark,
  Mail,
  Pill,
  Server,
  Shield,
  ShoppingCart,
  Star,
  Users,
  type LucideIcon,
} from "lucide-react";

import { ItemBadge } from "@/components/ItemCard";

/** The icons a folder can have. Names are stored in the vault, so they must not change. */
export const FOLDER_ICONS: Record<string, LucideIcon> = {
  folder: Folder,
  briefcase: Briefcase,
  home: House,
  bank: Landmark,
  mail: Mail,
  shopping: ShoppingCart,
  games: Gamepad2,
  people: Users,
  code: Code,
  cloud: Cloud,
  shield: Shield,
  heart: Heart,
  star: Star,
  redcross: Cross,
  medicine: Pill,
  web: Globe,
  server: Server,
};

/** The colours a folder can have; the first is the default. Names are stored in the vault. */
export const FOLDER_COLORS = [
  "blue",
  "gray",
  "red",
  "orange",
  "amber",
  "green",
  "teal",
  "purple",
  "pink",
] as const;

export const DEFAULT_ICON = "folder";
export const DEFAULT_COLOR = "blue";

/** Whole class names, because the styling tool only keeps names it can read in the source. */
const BADGE: Record<string, string> = {
  blue: "bg-blue-500/15 text-blue-700 dark:text-blue-300",
  gray: "bg-gray-500/15 text-gray-700 dark:text-gray-300",
  red: "bg-red-500/15 text-red-700 dark:text-red-300",
  orange: "bg-orange-500/15 text-orange-700 dark:text-orange-300",
  amber: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  green: "bg-green-500/15 text-green-700 dark:text-green-300",
  teal: "bg-teal-500/15 text-teal-700 dark:text-teal-300",
  purple: "bg-purple-500/15 text-purple-700 dark:text-purple-300",
  pink: "bg-pink-500/15 text-pink-700 dark:text-pink-300",
};

export const SWATCH: Record<string, string> = {
  blue: "bg-blue-500",
  gray: "bg-gray-500",
  red: "bg-red-500",
  orange: "bg-orange-500",
  amber: "bg-amber-500",
  green: "bg-green-500",
  teal: "bg-teal-500",
  purple: "bg-purple-500",
  pink: "bg-pink-500",
};

/** A name this version does not know (from a newer app) falls back to the default look. */
export function FolderBadge({ color, icon }: { color: string; icon: string }) {
  const Icon = FOLDER_ICONS[icon] ?? FOLDER_ICONS[DEFAULT_ICON];
  return (
    <ItemBadge className={BADGE[color] ?? BADGE[DEFAULT_COLOR]}>
      <Icon className="size-5" />
    </ItemBadge>
  );
}
