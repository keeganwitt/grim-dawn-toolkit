import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import type { MusicTrack } from "../types";

interface SoundtrackPlayerProps {
  activeGameDir: string | null;
}

type RepeatMode = "off" | "all" | "one";

function formatTime(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function SoundtrackPlayer({ activeGameDir }: SoundtrackPlayerProps) {
  const [tracks, setTracks] = useState<MusicTrack[]>([]);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [search, setSearch] = useState("");
  const [expansionFilter, setExpansionFilter] = useState("All");
  const [hideStingers, setHideStingers] = useState(true);

  const [currentTrack, setCurrentTrack] = useState<MusicTrack | null>(null);
  const [loadingTrackId, setLoadingTrackId] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [volume, setVolume] = useState(0.65);
  const [muted, setMuted] = useState(false);
  const [repeatMode, setRepeatMode] = useState<RepeatMode>("all");
  const [shuffle, setShuffle] = useState(false);
  const [statusNote, setStatusNote] = useState<string | null>(null);

  const audioRef = useRef<HTMLAudioElement | null>(null);
  const blobUrlRef = useRef<string | null>(null);

  useEffect(() => {
    if (!activeGameDir) {
      setTracks([]);
      return;
    }
    let cancelled = false;
    api
      .listSoundtrackTracks()
      .then((list) => {
        if (!cancelled) setTracks(list);
      })
      .catch(() => {
        if (!cancelled) setTracks([]);
      });
    return () => {
      cancelled = true;
    };
  }, [activeGameDir]);

  useEffect(() => {
    return () => {
      if (blobUrlRef.current) {
        URL.revokeObjectURL(blobUrlRef.current);
      }
    };
  }, []);

  useEffect(() => {
    const audio = audioRef.current;
    if (!audio) return;
    audio.volume = muted ? 0 : volume;
  }, [volume, muted]);

  const expansions = useMemo(() => {
    const seen = new Set<string>();
    for (const t of tracks) seen.add(t.expansion);
    return ["All", ...Array.from(seen)];
  }, [tracks]);

  const playableTracks = useMemo(() => {
    return tracks.filter((t) => {
      if (hideStingers && t.is_stinger) return false;
      if (expansionFilter !== "All" && t.expansion !== expansionFilter) return false;
      const q = search.trim().toLowerCase();
      if (q && !t.title.toLowerCase().includes(q) && !t.expansion.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [tracks, hideStingers, expansionFilter, search]);

  const playTrack = useCallback(async (track: MusicTrack) => {
    const audio = audioRef.current;
    if (!audio) return;
    setLoadingTrackId(track.id);
    setStatusNote(null);
    try {
      const raw = await api.loadSoundtrackTrack(track.arc_rel, track.entry_name);
      const blob = new Blob([raw], { type: "audio/ogg" });
      const url = URL.createObjectURL(blob);
      if (blobUrlRef.current) {
        URL.revokeObjectURL(blobUrlRef.current);
      }
      blobUrlRef.current = url;
      setCurrentTrack(track);
      setCurrentTime(0);
      setDuration(0);
      audio.src = url;
      audio.currentTime = 0;
      await audio.play();
      setPlaying(true);
    } catch (err) {
      setStatusNote(`Playback failed: ${String(err)}`);
      setPlaying(false);
    } finally {
      setLoadingTrackId(null);
    }
  }, []);

  const pickAdjacentTrack = useCallback(
    (direction: 1 | -1) => {
      const list = playableTracks.length > 0 ? playableTracks : tracks;
      if (list.length === 0) return;
      if (shuffle && list.length > 1) {
        const candidates = list.filter((t) => t.id !== currentTrack?.id);
        const next = candidates[Math.floor(Math.random() * candidates.length)] ?? list[0];
        void playTrack(next);
        return;
      }
      const idx = currentTrack ? list.findIndex((t) => t.id === currentTrack.id) : -1;
      const nextIdx =
        idx < 0 ? 0 : (idx + direction + list.length) % list.length;
      void playTrack(list[nextIdx]);
    },
    [playableTracks, tracks, shuffle, currentTrack, playTrack],
  );

  const handleTogglePlay = async () => {
    const audio = audioRef.current;
    if (!audio) return;
    if (!currentTrack) {
      const first = playableTracks[0] ?? tracks[0];
      if (first) await playTrack(first);
      return;
    }
    if (audio.paused) {
      try {
        await audio.play();
        setPlaying(true);
      } catch (err) {
        setStatusNote(String(err));
      }
    } else {
      audio.pause();
      setPlaying(false);
    }
  };

  const handleEnded = () => {
    const audio = audioRef.current;
    if (repeatMode === "one" && audio) {
      audio.currentTime = 0;
      void audio.play();
      return;
    }
    const list = playableTracks.length > 0 ? playableTracks : tracks;
    if (list.length === 0) {
      setPlaying(false);
      return;
    }
    if (repeatMode === "off" && !shuffle) {
      const idx = currentTrack ? list.findIndex((t) => t.id === currentTrack.id) : -1;
      if (idx < 0 || idx >= list.length - 1) {
        setPlaying(false);
        return;
      }
    }
    pickAdjacentTrack(1);
  };

  const cycleRepeat = () => {
    setRepeatMode((prev) => (prev === "off" ? "all" : prev === "all" ? "one" : "off"));
  };

  const handleExport = async (track: MusicTrack) => {
    const safeName = `${track.title.replace(/[\\/:*?"<>|]/g, "_")}.ogg`;
    const dest = await api.pickSaveOggPath(safeName);
    if (!dest) return;
    try {
      const written = await api.exportSoundtrackTrack(track.arc_rel, track.entry_name, dest);
      setStatusNote(
        `Exported "${track.title}" (${(written / (1024 * 1024)).toFixed(1)} MB) to ${dest}`,
      );
    } catch (err) {
      setStatusNote(`Export failed: ${String(err)}`);
    }
  };

  if (!activeGameDir || tracks.length === 0) {
    return null;
  }

  return (
    <div className="soundtrack-shell">
      <audio
        ref={audioRef}
        onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
        onLoadedMetadata={(e) => setDuration(e.currentTarget.duration || 0)}
        onEnded={handleEnded}
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
      />

      {drawerOpen && (
        <div className="soundtrack-drawer">
          <div className="soundtrack-drawer-head">
            <strong style={{ color: "var(--gold)" }}>
              Grim Dawn Soundtrack ({playableTracks.length} tracks)
            </strong>
            <div className="btn-row" style={{ alignItems: "center" }}>
              <input
                type="text"
                placeholder="Search tracks…"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                style={{ width: 200 }}
              />
              <select
                value={expansionFilter}
                onChange={(e) => setExpansionFilter(e.target.value)}
              >
                {expansions.map((exp) => (
                  <option key={exp} value={exp}>
                    {exp}
                  </option>
                ))}
              </select>
              <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12 }}>
                <input
                  type="checkbox"
                  checked={hideStingers}
                  onChange={(e) => setHideStingers(e.target.checked)}
                />
                Hide short stingers
              </label>
              <button type="button" onClick={() => setDrawerOpen(false)}>
                Close
              </button>
            </div>
          </div>

          {statusNote && (
            <div className="banner" style={{ margin: "6px 12px 0", padding: "6px 10px", fontSize: 12 }}>
              <span>{statusNote}</span>
              <button type="button" className="gd-mini-btn" onClick={() => setStatusNote(null)}>
                Dismiss
              </button>
            </div>
          )}

          <div className="soundtrack-list">
            {playableTracks.map((track) => {
              const isCurrent = currentTrack?.id === track.id;
              const isLoading = loadingTrackId === track.id;
              return (
                <div
                  key={track.id}
                  className={`soundtrack-row ${isCurrent ? "active" : ""}`}
                >
                  <button
                    type="button"
                    className="soundtrack-row-play"
                    onClick={() => void playTrack(track)}
                    disabled={isLoading}
                  >
                    <span className="soundtrack-row-icon">
                      {isLoading ? "…" : isCurrent && playing ? "❚❚" : "▶"}
                    </span>
                    <span className="soundtrack-row-title">{track.title}</span>
                    <span className="badge">{track.expansion}</span>
                    <span className="soundtrack-row-size">
                      {(track.size_bytes / (1024 * 1024)).toFixed(1)} MB
                    </span>
                  </button>
                  <button
                    type="button"
                    className="gd-mini-btn"
                    title="Export track as .ogg file"
                    onClick={() => void handleExport(track)}
                  >
                    Export .ogg
                  </button>
                </div>
              );
            })}
          </div>
        </div>
      )}

      <div className="soundtrack-bar">
        <div className="soundtrack-controls">
          <button
            type="button"
            className="soundtrack-icon-btn"
            title="Previous track"
            onClick={() => pickAdjacentTrack(-1)}
          >
            ⏮
          </button>
          <button
            type="button"
            className="soundtrack-icon-btn primary"
            title={playing ? "Pause" : "Play"}
            disabled={loadingTrackId !== null}
            onClick={() => void handleTogglePlay()}
          >
            {loadingTrackId ? "…" : playing ? "❚❚" : "▶"}
          </button>
          <button
            type="button"
            className="soundtrack-icon-btn"
            title="Next track"
            onClick={() => pickAdjacentTrack(1)}
          >
            ⏭
          </button>
          <button
            type="button"
            className={`soundtrack-icon-btn ${shuffle ? "active" : ""}`}
            title={shuffle ? "Shuffle: On" : "Shuffle: Off"}
            onClick={() => setShuffle((v) => !v)}
          >
            🔀
          </button>
          <button
            type="button"
            className={`soundtrack-icon-btn ${repeatMode !== "off" ? "active" : ""}`}
            title={`Repeat: ${repeatMode === "off" ? "Off" : repeatMode === "all" ? "All" : "One"}`}
            onClick={cycleRepeat}
          >
            {repeatMode === "one" ? "🔂" : "🔁"}
          </button>
        </div>

        <button
          type="button"
          className="soundtrack-now-playing"
          onClick={() => setDrawerOpen((v) => !v)}
          title="Open soundtrack track list"
        >
          <span className="soundtrack-now-title">
            {currentTrack ? currentTrack.title : "Soundtrack — Choose a track…"}
          </span>
          {currentTrack && <span className="badge gold">{currentTrack.expansion}</span>}
        </button>

        <div className="soundtrack-scrub">
          <span className="soundtrack-time">{formatTime(currentTime)}</span>
          <input
            type="range"
            min={0}
            max={duration || 1}
            step={0.5}
            value={Math.min(currentTime, duration || 1)}
            disabled={!currentTrack || duration === 0}
            onChange={(e) => {
              const t = Number(e.target.value);
              setCurrentTime(t);
              if (audioRef.current) audioRef.current.currentTime = t;
            }}
          />
          <span className="soundtrack-time">{formatTime(duration)}</span>
        </div>

        <div className="soundtrack-right">
          <button
            type="button"
            className="soundtrack-icon-btn"
            title={muted ? "Unmute" : "Mute"}
            onClick={() => setMuted((v) => !v)}
          >
            {muted || volume === 0 ? "🔇" : volume < 0.5 ? "🔉" : "🔊"}
          </button>
          <input
            type="range"
            className="soundtrack-vol"
            min={0}
            max={1}
            step={0.02}
            value={muted ? 0 : volume}
            onChange={(e) => {
              const v = Number(e.target.value);
              setVolume(v);
              if (v > 0 && muted) setMuted(false);
            }}
          />
          {currentTrack && (
            <button
              type="button"
              className="gd-mini-btn"
              title="Export current track as .ogg"
              onClick={() => void handleExport(currentTrack)}
            >
              Export
            </button>
          )}
          <button
            type="button"
            className={drawerOpen ? "primary" : ""}
            style={{ padding: "4px 10px", fontSize: 12 }}
            onClick={() => setDrawerOpen((v) => !v)}
          >
            ♫ Tracks ({playableTracks.length})
          </button>
        </div>
      </div>
    </div>
  );
}
