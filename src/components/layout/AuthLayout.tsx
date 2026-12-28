import { useState, ReactNode } from "react";
import { ShieldCheck, Zap, TrendingUp, ArrowLeft } from "lucide-react";
import { useNavigate } from "react-router-dom";
import markLogo from "../../assets/app-icon.webp";
import savannaArt from "../../assets/bg/savanna.webp";
import lightArt from "../../assets/bg/light.webp";
import graphiteArt from "../../assets/bg/graphite.webp";
import { scene } from "../../lib/greeting";

const SCENES = { savanna: savannaArt, light: lightArt, graphite: graphiteArt };

interface AuthLayoutProps {
  children: ReactNode;
  title: string;
  subtitle: string;
  showBack?: boolean;
  /** Tighter spacing for long forms so the screen never needs to scroll. */
  compact?: boolean;
  /** Replaces the round logo above the title (e.g. an avatar picker). */
  headerIcon?: ReactNode;
}

export function AuthLayout({ children, title, subtitle, showBack = false, compact = false, headerIcon }: AuthLayoutProps) {
  const navigate = useNavigate();
  // chosen once, so the picture does not change while someone is typing
  const [art] = useState(() => SCENES[scene(new Date())]);

  return (
    <div className="h-screen w-full flex font-sans overflow-hidden selection:bg-neon-cyan selection:text-black" style={{ background: `linear-gradient(90deg, rgb(5 11 20 / 0.74), rgb(5 11 20 / 0.45)), url(${art}) center / cover` }}>
      {/* Left Branding Panel */}
      <aside aria-label="About Likizo" className="hidden lg:flex w-[50%] relative flex-col justify-between p-14 overflow-hidden border-r border-white/5">
        <div className="absolute top-[-20%] left-[-10%] w-[600px] h-[600px] bg-cyan-600/20 rounded-full filter blur-[120px] animate-blob" />
        <div className="absolute bottom-[-10%] right-[-10%] w-[500px] h-[500px] bg-blue-600/10 rounded-full filter blur-[100px] animate-blob animation-delay-2000" />

        <div className="relative z-10 flex items-center gap-4">
          <img src={markLogo} alt="Likizo" className="w-12 h-12 rounded-xl shadow-[0_0_20px_rgba(0,229,255,0.4)]" />
          <div>
            <h1 className="text-white font-bold text-2xl tracking-tight">Likizo</h1>
            <p className="text-neon-cyan text-micro tracking-[0.3em] uppercase font-semibold">HR Suite</p>
          </div>
        </div>

        <div className="relative z-10">
          <h2 className="text-[48px] font-bold text-white leading-[1.1] mb-6">
            Time off, <br />
            made simple.
          </h2>
          <p className="text-body-lg text-white/85 max-w-md leading-relaxed">
            Leave and absence for your organisation, kept in an encrypted database on this computer.
          </p>
        </div>

        <div className="relative z-10 flex items-center gap-12 border-t border-white/10 pt-8">
          <div className="flex flex-col items-center text-center gap-3">
            <ShieldCheck className="w-8 h-8 text-neon-cyan" />
            <span className="text-body-sm text-white font-medium">Secure<br />& Private</span>
          </div>
          <div className="w-px h-12 bg-white/10" />
          <div className="flex flex-col items-center text-center gap-3">
            <Zap className="w-8 h-8 text-neon-cyan" />
            <span className="text-body-sm text-white font-medium">Fast<br />& Reliable</span>
          </div>
          <div className="w-px h-12 bg-white/10" />
          <div className="flex flex-col items-center text-center gap-3">
            <TrendingUp className="w-8 h-8 text-neon-cyan" />
            <span className="text-body-sm text-white font-medium">Built for<br />Your Business</span>
          </div>
        </div>

        <div className="relative z-10 text-center text-micro text-dark-muted tracking-[0.2em] uppercase">
          Likizo HR Suite • Work Smarter
        </div>
      </aside>

      {/* Right Form Panel */}
      <main className="flex-1 min-h-0 flex items-center justify-center p-6 relative z-10 overflow-hidden">
        <div className={`w-full max-w-[480px] glass-card animate-slide-up ${compact ? "p-7" : "p-10"}`}>
          {showBack && (
            <button onClick={() => navigate("/login")} className="flex items-center gap-2 text-body-sm text-dark-muted hover:text-white transition-colors mb-6">
              <ArrowLeft className="w-4 h-4" /> Back to Login
            </button>
          )}

          <div className={`text-center ${compact ? "mb-5" : "mb-10"}`}>
            {headerIcon ?? (
              <div className="w-20 h-20 mx-auto rounded-full bg-[#050B14] border-2 border-neon-cyan flex items-center justify-center shadow-[0_0_30px_rgba(0,229,255,0.3)] mb-6">
                <img src={markLogo} alt="Likizo" className="w-10 h-10" />
              </div>
            )}
            <h2 className={`${compact ? "text-h2 mt-3" : "text-h1"} font-bold text-white mb-1`}>{title}</h2>
            <p className="text-body text-dark-muted">{subtitle}</p>
          </div>

          {children}
        </div>
      </main>
    </div>
  );
}
