import { useState, useEffect, useLayoutEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import {
  Settings,
  Star,
  X,
  Search,
  Gamepad2,
  Clock3,
  Radio,
  RefreshCw,
  Power,
  Square,
  CirclePlus,
  MonitorPlay,
  BookOpen,
  Check,
} from "lucide-react";
import { toast } from "sonner";
import { Toaster } from "@/components/ui/sonner";
import { Button } from "@/components/ui/button";
import logo from "../mark.svg";
import "./index.css";
import "./playmark.css";

type Game = {
  id: string;
  name: string;
  icon: string;
  steam: string;
  genre: string;
};
type Status = {
  active: Game | null;
  discord: boolean;
  session_file: string;
  running: Game[];
  automatic: boolean;
  start: number;
  detected: number;
  note: string;
};
const initial: Status = {
  active: null,
  discord: false,
  session_file: "",
  running: [],
  automatic: true,
  start: 0,
  detected: 0,
  note: "",
};
const tabs = ["Catalog", "Favorites", "Recent"] as const;
const icons = [BookOpen, Star, Clock3];
function read(key: string): Game[] {
  try {
    return JSON.parse(localStorage.getItem(key) || "[]") ?? [];
  } catch {
    return [];
  }
}
function save(key: string, value: Game[]) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    toast.error("Could not save changes on this PC.");
  }
}
const norm = (q: string) => q.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
function same(a: Game, b?: Game | null) {
  return a.id === b?.id || !!(a.steam && a.steam === b?.steam);
}
function duration(seconds: number) {
  const n = Math.max(0, seconds);
  return [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60]
    .map((s) => String(s).padStart(2, "0"))
    .join(":");
}
// Version 1.1 used one switch for artwork and Steam search.
const artworkEnabled = () =>
  (localStorage.getItem("artwork") ?? localStorage.getItem("online")) !== "no";
const steamSearchEnabled = () => localStorage.getItem("online") === "yes";
const cache = new Map<string, string>();
function Art({ game: g, wide = false }: { game: Game; wide?: boolean }) {
  const [i, next] = useState(0);
  const [poster, setPoster] = useState(cache.get(g.steam) || "");
  useEffect(() => {
    if (!artworkEnabled() || !wide || !g.steam || cache.has(g.steam)) return;
    let live = true;
    const timer = setTimeout(
      () =>
        invoke<string>("banner", { steam: g.steam })
          .then((url) => {
            cache.set(g.steam, url);
            if (live) {
              next(0);
              setPoster(url);
            }
          })
          .catch(() => {}),
      280,
    );
    return () => {
      clearTimeout(timer);
      live = false;
    };
  }, [g.steam, wide]);
  if (!artworkEnabled())
    return wide ? null : (
      <div className="art initials" aria-hidden="true">
        {g.name
          .split(/\s+/)
          .slice(0, 2)
          .map((word) => [...word][0])
          .join("")
          .toUpperCase()}
      </div>
    );
  if (wide && !poster) return null;
  const urls = [
    ...new Set((wide ? [poster, g.icon] : [g.icon, poster]).filter(Boolean)),
  ];
  if (wide && !urls[i]) return null;
  return (
    <div className={wide ? "poster" : "art"}>
      {urls[i] ? (
        <img
          src={urls[i]}
          loading={wide ? "eager" : "lazy"}
          alt=""
          className={wide && urls[i] !== poster ? "compact" : ""}
          onError={() => next(i + 1)}
        />
      ) : (
        <Gamepad2 size={wide ? 64 : 24} />
      )}
    </div>
  );
}
function App() {
  const [status, setStatus] = useState(initial),
    [selected, pick] = useState<Game | null>(null);
  const [tab, setTab] = useState(0),
    [q, setQ] = useState(""),
    [limit, more] = useState(50);
  const [games, list] = useState<Game[]>([]),
    [online, steamList] = useState<Game[]>([]);
  const [fav, favorites] = useState(() => read("stars")),
    [recent, history] = useState(() => read("recent"));
  const [busy, working] = useState(false),
    [loading, wait] = useState(true),
    [net, network] = useState("");
  const [allowArtwork, setArtwork] = useState(artworkEnabled);
  const [allowSteam, setSteam] = useState(steamSearchEnabled);
  const [sessionInfo, setSessionInfo] = useState<{
    id: string;
    name: string | null;
  } | null>(null);
  const [auto, automatic] = useState(true),
    [count, total] = useState(0),
    [updating, update] = useState(false);
  const [revision, refresh] = useState(0),
    [now, time] = useState(Date.now()),
    [error, report] = useState("");
  const input = useRef<HTMLInputElement>(null),
    pane = useRef<HTMLDivElement>(null),
    dialog = useRef<HTMLDialogElement>(null);
  const query = q.trim();
  const native = status.automatic && status.running.length > 0;
  const active = status.active;
  const current = active || (native ? status.running[0] : undefined);
  const poll = () =>
    invoke<Status>("status")
      .then((s) => {
        setStatus(s);
        time(Date.now());
        report("");
      })
      .catch(() =>
        report(
          "Playmark lost its connection. Close the app and open it again.",
        ),
      );
  useEffect(() => {
    poll();
    invoke<number>("settings")
      .then(total)
      .catch((e) => toast.error(String(e)));
    const id = setInterval(poll, 1000);
    function keys(e: KeyboardEvent) {
      if (dialog.current?.open) return;
      if (e.ctrlKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        input.current?.select();
      }
      if (e.key === "Escape") {
        setQ("");
        input.current?.focus();
      }
    }
    window.addEventListener("keydown", keys);
    return () => {
      clearInterval(id);
      window.removeEventListener("keydown", keys);
    };
  }, []);
  useEffect(() => {
    more(50);
    pane.current?.scrollTo(0, 0);
  }, [q, tab]);
  useLayoutEffect(() => {
    let live = true;
    if (tab !== 0) {
      wait(false);
      return;
    }
    wait(true);
    const id = setTimeout(
      () =>
        invoke<Game[]>("search", { query, limit })
          .then((data) => {
            if (live) {
              list(data);
              pick((prev) => {
                if (prev?.id === "m:" + query.toLowerCase()) return prev;
                return data.find((g) => same(g, prev)) ?? data[0] ?? null;
              });
            }
          })
          .catch((e) => {
            if (live) {
              list([]);
              toast.error(String(e));
            }
          })
          .finally(() => {
            if (live) wait(false);
          }),
      80,
    );
    return () => {
      live = false;
      clearTimeout(id);
    };
  }, [query, tab, limit, revision]);
  useEffect(() => {
    steamList([]);
    network("");
    if (!steamSearchEnabled() || tab || query.length < 2) return;
    let live = true;
    network("Searching Steam…");
    const id = setTimeout(
      () =>
        invoke<Game[]>("steam", { query })
          .then((data) => {
            if (live) {
              steamList(data);
              network("");
            }
          })
          .catch(() => {
            if (live) network("Steam is unavailable. Showing local results.");
          }),
      450,
    );
    return () => {
      clearTimeout(id);
      live = false;
    };
  }, [query, tab, revision]);
  const extra = online.filter(
    (g) => !games.some((b) => same(g, b) || norm(g.name) === norm(b.name)),
  );
  const merged = [...games, ...extra];
  if (query)
    merged.sort(
      (a, b) =>
        Number(norm(b.name) === norm(query)) -
        Number(norm(a.name) === norm(query)),
    );
  const rows = tab
    ? (tab === 1 ? fav : recent).filter((g) =>
        norm(g.name).includes(norm(query)),
      )
    : merged;
  const manual: Game = {
    id: "m:" + query.toLowerCase(),
    name: query,
    genre: "Custom title",
    icon: "",
    steam: "",
  };
  const canAdd =
    !tab &&
    query.length > 0 &&
    !rows.some((g) => g.name.toLowerCase() === query.toLowerCase());
  const game =
    rows.find((g) => same(g, selected)) ??
    (canAdd && same(manual, selected) ? manual : rows[0]);
  const gameId = game?.id;
  const gameName = game?.name;
  useEffect(() => {
    setSessionInfo(null);
    if (!gameId || !gameName || loading) return;
    let live = true;
    invoke<string | null>("session_name", {
      game: { id: gameId, name: gameName, steam: "", icon: "", genre: "" },
    })
      .then((name) => {
        if (live) setSessionInfo({ id: gameId, name });
      })
      .catch((e) => {
        if (live) toast.error(String(e));
      });
    return () => {
      live = false;
    };
  }, [gameId, gameName, loading]);
  const preview = sessionInfo?.id === gameId ? sessionInfo : null;
  function star(g: Game) {
    const on = fav.some((t) => same(t, g));
    const next = on ? fav.filter((t) => !same(t, g)) : [g, ...fav];
    favorites(next);
    save("stars", next);
    toast(on ? "Removed from favorites" : "Added to favorites");
  }
  async function prefs() {
    try {
      const n = await invoke<number>("settings");
      setArtwork(artworkEnabled());
      setSteam(steamSearchEnabled());
      total(n);
      automatic(status.automatic);
      dialog.current?.showModal();
    } catch (e) {
      toast.error(String(e));
    }
  }
  const [problem, setProblem] = useState("");
  async function apply() {
    const reload =
      allowArtwork !== artworkEnabled() || allowSteam !== steamSearchEnabled();
    try {
      await invoke("configure", { automatic: auto });
      localStorage.setItem("artwork", allowArtwork ? "yes" : "no");
      localStorage.setItem("online", allowSteam ? "yes" : "no");
      setProblem("");
      dialog.current?.close();
      if (reload) {
        location.reload();
        return;
      }
      toast.success("Settings saved");
      await poll();
    } catch (e) {
      setProblem(String(e));
    }
  }
  async function download() {
    update(true);
    setProblem("");
    try {
      const n = await invoke<number>("refresh");
      total(n);
      refresh((x) => x + 1);
      setProblem("Catalog updated.");
    } catch (e) {
      setProblem(String(e));
    } finally {
      update(false);
    }
  }
  async function play(g: Game) {
    working(true);
    try {
      const s = await invoke<Status>("show_game", {
        game: g,
      });
      setStatus(s);
      time(Date.now());
      const next = [g, ...recent.filter((t) => !same(g, t))].slice(0, 40);
      history(next);
      save("recent", next);
      toast.success("Session started for " + g.name);
    } catch (e) {
      toast.error(String(e));
      await poll();
    } finally {
      working(false);
    }
  }
  async function stop() {
    working(true);
    try {
      setStatus(await invoke<Status>("stop"));
    } catch (e) {
      toast.error(String(e));
    } finally {
      working(false);
    }
  }
  function chooseTab(n: number) {
    setTab(n);
    setQ("");
    pick(null);
  }
  return (
    <>
      <Toaster position="bottom-center" duration={2600} />
      <header>
        <div className="word">
          <img width="31" src={logo} alt="" />
          Playmark
        </div>
        <nav aria-label="Library">
          {tabs.map((t, i) => {
            const Icon = icons[i];
            return (
              <button
                aria-current={tab === i ? "page" : undefined}
                onClick={() => chooseTab(i)}
                key={t}
              >
                <Icon size={17} />
                {t}
              </button>
            );
          })}
        </nav>
        <div className="tools">
          <span className={status.discord ? "connected" : ""}>
            <Radio size={16} />
            {status.discord ? "Discord is open" : "Discord is closed"}
          </span>
          <Button
            variant="ghost"
            size="icon"
            title="Settings"
            aria-label="Settings"
            onClick={prefs}
          >
            <Settings />
          </Button>
        </div>
      </header>
      {error && <div role="alert">{error}</div>}
      <main>
        <section className="library">
          <div className="bar">
            <label className="search">
              <Search size={20} />
              <input
                type="text"
                autoFocus
                maxLength={128}
                ref={input}
                placeholder={
                  tab
                    ? "Search " + tabs[tab].toLowerCase()
                    : "Search games by name"
                }
                aria-label="Search games"
                value={q}
                onChange={(e) => setQ(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && game && !loading) pick(game);
                }}
              />
              {q ? (
                <button
                  type="button"
                  aria-label="Clear search"
                  onClick={() => {
                    setQ("");
                    input.current?.focus();
                  }}
                >
                  <X size={18} />
                </button>
              ) : (
                <kbd>Ctrl K</kbd>
              )}
            </label>
            <div className="meta">
              <h1>
                {tab ? tabs[tab] : query ? "Search results" : "Game picks"}
              </h1>
              {tab === 2 && recent.length > 0 ? (
                <button
                  onClick={() => {
                    history([]);
                    save("recent", []);
                  }}
                >
                  Clear history
                </button>
              ) : !tab && !query ? (
                <span>{count.toLocaleString("en-US")} local titles</span>
              ) : (
                <span>{loading ? "Searching…" : net}</span>
              )}
            </div>
          </div>
          <div className="results" ref={pane} aria-busy={loading}>
            {loading ? (
              <p className="empty">Searching for games…</p>
            ) : (
              <>
                {rows.map((g) => (
                  <div
                    key={g.id}
                    className={"row " + (same(g, game) ? "chosen" : "")}
                  >
                    <button
                      onClick={() => pick(g)}
                      className="selectGame"
                      aria-pressed={same(g, game)}
                    >
                      <Art game={g} />
                      <span className="info">
                        <strong>{g.name}</strong>
                        <small>
                          {(g.id.startsWith("m:") ? "Custom title" : g.genre) ||
                            (g.steam ? "Steam" : "Discord catalog")}
                        </small>
                      </span>
                      {same(g, current) && (
                        <Radio size={18} className="connected" />
                      )}
                    </button>
                    <button
                      className="star"
                      title={
                        fav.some((f) => same(f, g))
                          ? "Remove from favorites"
                          : "Add to favorites"
                      }
                      aria-label={"Favorite " + g.name}
                      aria-pressed={fav.some((f) => same(f, g))}
                      onClick={() => star(g)}
                    >
                      <Star
                        size={18}
                        fill={
                          fav.some((f) => same(f, g)) ? "currentColor" : "none"
                        }
                      />
                    </button>
                  </div>
                ))}
                {!rows.length && (
                  <div className="empty">
                    <Gamepad2 size={32} />
                    <strong>
                      {query
                        ? "No matches"
                        : tab === 1
                          ? "No favorites yet"
                          : "No recent games"}
                    </strong>
                    <p>
                      {canAdd
                        ? "Use the title you typed or try another spelling."
                        : query
                          ? "Try a different title."
                          : tab === 1
                            ? "Click the star beside a game to save it here."
                            : "Games you start sessions for will appear here."}
                    </p>
                    {tab !== 0 && (
                      <Button variant="outline" onClick={() => chooseTab(0)}>
                        Browse catalog
                      </Button>
                    )}
                  </div>
                )}
                {canAdd && (
                  <button
                    className="manual"
                    aria-pressed={same(manual, game)}
                    onClick={() => pick(manual)}
                  >
                    {same(manual, game) ? (
                      <Check size={18} />
                    ) : (
                      <CirclePlus size={18} />
                    )}
                    Use “{query}”
                  </button>
                )}
                {!tab && games.length === limit && limit < 500 && (
                  <Button
                    variant="ghost"
                    className="w-full"
                    onClick={() => more(limit + 50)}
                  >
                    Show more games
                  </Button>
                )}
                {!tab && limit === 500 && games.length === 500 && (
                  <p>Type a more specific name to narrow the results.</p>
                )}
              </>
            )}
          </div>
        </section>
        <aside>
          <h2>Session preview</h2>
          {game && !loading ? (
            <>
              <Art key={"wide" + game.id} game={game} wide />
              <div className="preview">
                <Art key={game.id} game={game} />
                <div>
                  <span>
                    {same(game, active) ? "Session running" : "Selected game"}
                  </span>
                  <strong>{game.name}</strong>
                  <small>
                    <Clock3 size={14} />
                    {same(game, active)
                      ? duration(Math.floor(now / 1000) - status.start)
                      : "00:00:00"}
                  </small>
                </div>
              </div>
              {same(game, active) ? (
                <Button className="cta" disabled>
                  <Check />
                  Session running
                </Button>
              ) : (
                <Button
                  className="cta"
                  disabled={busy || native || !preview}
                  onClick={() => play(game)}
                >
                  <Radio />
                  {busy
                    ? "Opening…"
                    : active
                      ? "Switch session"
                      : preview?.name
                        ? "Start session"
                        : preview
                          ? "Start local timer"
                          : "Checking title…"}
                </Button>
              )}
              {native && (
                <p>
                  Automatic detection is on while {current?.name} runs.{" "}
                  <button className="link" onClick={prefs}>
                    Change detection settings
                  </button>
                </p>
              )}
              {!native && preview && (
                <p>
                  {preview.name ? (
                    <>
                      Opens <strong className="fileName">{preview.name}</strong>{" "}
                      as a Playmark companion.{" "}
                      {status.discord
                        ? "Check Discord for detection."
                        : "Discord is closed."}
                    </>
                  ) : (
                    "No matching filename in the bundled catalog. Only a local timer is available."
                  )}
                </p>
              )}
            </>
          ) : (
            <p>
              {loading
                ? "Waiting for search results…"
                : "Select a game to preview your activity."}
            </p>
          )}
          <div className="session" aria-label="Activity">
            <h2>
              {native
                ? "Game detected on this PC"
                : active
                  ? "Playmark session"
                  : "Current activity"}
            </h2>
            {current ? (
              <div className="live">
                <MonitorPlay size={20} />
                <div>
                  <strong>{current.name}</strong>
                  {native && status.detected > 0 && (
                    <small>
                      {duration(Math.floor(now / 1000) - status.detected)} since
                      detection
                    </small>
                  )}
                  {active && (
                    <small>
                      {duration(Math.floor(now / 1000) - status.start)}
                    </small>
                  )}
                </div>
                {active && (
                  <Button disabled={busy} variant="outline" onClick={stop}>
                    <Square size={14} />
                    Stop
                  </Button>
                )}
              </div>
            ) : (
              <p>No session running.</p>
            )}
            {native && (
              <p>
                Working on a Quest? Check progress in Discord. This timer only
                measures how long Playmark has seen the game running.
              </p>
            )}
            {active && !status.note && (
              <p>
                {status.session_file} is open. Minimize it to keep the session
                running.
              </p>
            )}
            {status.note && <p>{status.note}</p>}
          </div>
        </aside>
      </main>
      <dialog
        ref={dialog}
        onClose={() => setProblem("")}
        aria-labelledby="settings-title"
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            apply();
          }}
        >
          <div className="line">
            <h2 id="settings-title">Settings</h2>
            <Button
              type="button"
              size="icon"
              variant="ghost"
              aria-label="Close"
              onClick={() => dialog.current?.close()}
            >
              <X />
            </Button>
          </div>
          <p>
            Playmark opens a separate session window. It doesn’t launch the game
            or send Rich Presence updates. Discord decides what appears on your
            profile.
          </p>
          <label className="toggle">
            <input
              type="checkbox"
              checked={auto}
              onChange={(e) => automatic(e.target.checked)}
            />
            Give running games priority
          </label>
          <p>End the session window when another game opens.</p>
          <label className="toggle">
            <input
              type="checkbox"
              checked={allowArtwork}
              onChange={(e) => setArtwork(e.target.checked)}
            />
            Load game logos and covers
          </label>
          <p>
            Images load from Discord and Steam. Steam receives game IDs for
            covers.
          </p>
          <label className="toggle">
            <input
              type="checkbox"
              checked={allowSteam}
              onChange={(e) => setSteam(e.target.checked)}
            />
            Search Steam
          </label>
          <p>Send searches of two or more characters to Steam as you type.</p>
          <div className="line">
            <strong>{count.toLocaleString("en-US")} local titles</strong>
            <Button
              variant="outline"
              type="button"
              disabled={updating}
              onClick={download}
            >
              <RefreshCw />
              {updating ? "Updating…" : "Update catalog"}
            </Button>
          </div>
          <p>
            Your lists stay on this PC. Updating the catalog downloads game data
            from Discord.
          </p>
          <p>Closing Playmark also closes the session window.</p>
          {problem && <p role="alert">{problem}</p>}
          <div className="line">
            <Button
              type="button"
              variant="ghost"
              onClick={() => invoke("quit")}
            >
              <Power />
              Quit
            </Button>
            <Button type="submit">Save</Button>
          </div>
        </form>
      </dialog>
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
