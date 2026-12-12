/** Says whether the running game is really showing the picture settings. */
import { go, launchFor, runningFor, useApp, useBuild } from "@/lib/store";
import type { BuildDetail } from "@/lib/types";
import { Button, Note, Tag } from "@/ui";

export function LiveState({ detail }: { detail: BuildDetail | null }) {
  const build = useBuild();
  const running = useApp((s) => runningFor(s, build?.id));
  const use = useApp((s) => !!build && launchFor(s.config, build.id).use_hook);
  if (!build) return <Tag>No build chosen</Tag>;
  const can = detail?.can.live_look;
  if (running?.status) {
    const s = running.status;
    if (s.error) return <Tag tone="bad" tip={`The build could not apply the picture settings (${s.error}). The game shows its own picture.`}>Not applied in the game</Tag>;
    if (!s.up_to_date) return <Tag tone="info">Sending to the game</Tag>;
    return s.grade_active
      ? <Tag tone="good" tip="The running build reports that it applies these settings to every frame.">Live in the game</Tag>
      : <Tag tone="info" tip="These settings change nothing, so the build leaves the game's picture untouched.">Connected, nothing to change</Tag>;
  }
  if (running) return <Tag tone="warn" tip="This build was started without live picture controls.">The running game is not connected</Tag>;
  if (!detail) return null;
  if (can === "native" || (can === "hook" && use)) return <Tag tip="Saved settings are used from the first frame.">Used when you start the game</Tag>;
  return <Tag tone="warn">{can === "hook" ? "Live controls are off for this build" : "This build cannot use these"}</Tag>;
}

export function LiveNote({ detail }: { detail: BuildDetail | null }) {
  const build = useBuild();
  const use = useApp((s) => !!build && launchFor(s.config, build.id).use_hook);
  const ours = useApp((s) => s.report.builds.some((b) => b.family === "vi-tweaks-build"));
  if (!build || !detail) return null;
  const can = detail.can.live_look;
  if (can === "native" || (can === "hook" && use)) return null;
  return (
    <Note tone="warn">
      {can === "hook"
        ? <><b>{build.name} needs the VI Tweaks library for this.</b> Turn on live picture controls under Builds, Starting.</>
        : <><b>{build.name} has no way to take picture settings from outside.</b> You can still try looks on the preview{ours ? ", and use them in the vi-tweaks build." : "."}</>}
      <div className="row"><Button small onClick={() => go("builds")}>Open Builds</Button></div>
    </Note>
  );
}
