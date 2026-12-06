import { useEffect } from 'react';
import { Nav } from './Nav';
import { ExtractionWatcher } from './ExtractionWatcher';
import { ExtractionOverlay } from './ExtractionOverlay';
import { useLocation } from 'react-router-dom';
import { api } from '../ipc';
import { useSettingsStore } from '../store/settings';

/** Translucent surfaces can sit over a bright or a dark backdrop. Sample the
 *  rendered pixels just inside the rail and the panel, then let CSS pick black
 *  or white foregrounds for that surface instead of trusting the theme alone. */
function useBackdropContrast() {
  const glass = useSettingsStore((s) => s.glass);
  const theme = useSettingsStore((s) => s.theme);

  useEffect(() => {
    let timer: number | undefined;
    let cancelled = false;

    const sample = async () => {
      if (!document.hasFocus()) return;
      const [navLum, panelLum] = await Promise.all([
        api.window.sampleLuminance(20, 6).catch(() => null),
        api.window.sampleLuminance(Math.max(0, window.innerWidth - 10), 6).catch(() => null),
      ]);
      if (cancelled) return;
      const root = document.documentElement;
      const darkTheme = root.classList.contains('dark');
      if (navLum != null) {
        root.dataset.navTone = navLum > 0.5 ? 'light' : 'dark';
      }
      const panel = document.querySelector<HTMLElement>('.app-panel');
      if (panel && panelLum != null) {
        const panelLight = panelLum > 0.55;
        // Dark theme + light backdrop: flip this panel's dark tokens to light.
        panel.dataset.flip = darkTheme && panelLight ? '1' : '0';
        // Light theme + dark backdrop: scoped .dark class reuses the dark styles.
        const needsDark = !darkTheme && !panelLight;
        panel.classList.toggle('dark', needsDark);
        panel.dataset.tone = panelLight ? 'light' : 'dark';
      }
    };

    const start = () => {
      window.clearInterval(timer);
      window.setTimeout(sample, 150);
      timer = window.setInterval(sample, 1500);
    };
    start();
    window.addEventListener('focus', start);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      window.removeEventListener('focus', start);
    };
  }, [glass, theme]);
}

/** Main-window shell. Global appearance tokens (theme, accent, UI scale) are
 *  applied by SettingsLoader so popup windows share them. */
export function Layout({ children }: { children: React.ReactNode }) {
  const { pathname } = useLocation();
  useBackdropContrast();
  // Only top-level sections replay the page entrance. Settings sub-tabs animate
  // their own right-hand panel, so switching tabs must not re-animate the whole
  // content area.
  const section = pathname.split('/')[1] || 'dictionary';

  return (
    <div className="app-bg h-screen overflow-hidden text-slate-900 dark:text-slate-100">
      <ExtractionWatcher />
      <Nav />
      <main className="app-main">
        {/* Keying on the pathname replays the entrance animation on every
            route change (including settings sub-tabs). The panel carries the
            rounded corners; the main's own surface sits underneath so the
            corner notches show the rail colour instead of the raw backdrop. */}
        <div key={section} className="app-panel page-enter">
          <div className="mx-auto w-full max-w-5xl">{children}</div>
        </div>
      </main>
      <ExtractionOverlay />
    </div>
  );
}
