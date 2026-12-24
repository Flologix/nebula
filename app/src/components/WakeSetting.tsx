import type { MarvConfig } from "../lib/backend";

export type Wake = "on" | "off" | "rules";

/** "Let chats wake each other" (`mesh.wake`): the same row in Teams and in Settings. */
export function WakeSetting({ config, onChange }: { config: MarvConfig; onChange: (wake: Wake) => void }) {
  return (
    <label className="place-row setting">
      <span>
        <b>Let chats wake each other</b>
        <span className="place-meta">whose messages start work in an idle chat; the others wait for you</span>
      </span>
      <select value={config.meshWake === null ? "rules" : config.meshWake ? "on" : "off"} onChange={(e) => onChange(e.target.value as Wake)}>
        <option value="rules">chats you connected (default)</option>
        <option value="on">also ones you allowed just once</option>
        <option value="off">never</option>
      </select>
    </label>
  );
}
