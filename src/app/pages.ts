import {
  Activity, Blocks, Gauge, History, House, Layers, MonitorUp, Palette, Package, Save, Settings, SunMedium, Users, type LucideIcon,
} from "lucide-react";
import type { Page } from "@/lib/store";

export const PAGES: { id: Page; name: string; icon: LucideIcon; words: string }[][] = [
  [
    { id: "overview", name: "Overview", icon: House, words: "home start status ready" },
    { id: "builds", name: "Builds", icon: Package, words: "manager graphics options settings launch output log" },
    { id: "community", name: "Community", icon: Users, words: "portwatch ranking score reports compare" },
  ],
  [
    { id: "picture", name: "Picture", icon: Palette, words: "visual colour color grade exposure contrast vibrance preset sharpen" },
    { id: "hdr", name: "HDR", icon: SunMedium, words: "nits paper white peak brightness display" },
  ],
  [
    { id: "optimize", name: "Optimize", icon: Gauge, words: "recommendations fps smooth quality" },
    { id: "upscaling", name: "Upscaling", icon: MonitorUp, words: "dlss fsr xess frame generation library" },
    { id: "shaders", name: "Shaders", icon: Layers, words: "cache preload clear backup custom compile" },
    { id: "performance", name: "Performance", icon: Activity, words: "record frame time fps compare csv" },
  ],
  [
    { id: "saves", name: "Saves", icon: Save, words: "saved games backup restore copy transfer progress slots" },
    { id: "mods", name: "Mods", icon: Blocks, words: "addons tools hub" },
  ],
  [
    { id: "history", name: "History", icon: History, words: "undo changes rollback" },
    { id: "settings", name: "Settings", icon: Settings, words: "folders theme accent online diagnostics" },
  ],
];
