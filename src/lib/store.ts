import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { applyTheme, readStoredTheme, storeTheme, type ThemeId } from "./themes";

interface User {
  user_id: string;
  full_name: string;
  role: string;
  avatar: string | null;
}

interface AuthState {
  user: User | null;
  isSetup: boolean | null;
  /** Whether the seven setup steps are finished; unknown until signed in. */
  setupDone: boolean | null;
  setSetupDone: (done: boolean) => void;
  theme: ThemeId;
  setUser: (user: User | null) => void;
  setIsSetup: (isSetup: boolean) => void;
  setTheme: (theme: ThemeId) => void;
}

const initialTheme = readStoredTheme();
applyTheme(initialTheme);

export const useAuthStore = create<AuthState>((set) => ({
  user: null,
  isSetup: null,
  setupDone: null,
  setSetupDone: (setupDone) => set({ setupDone }),
  theme: initialTheme,
  setUser: (user) => {
    // signing out ends the backend session too
    if (!user) invoke("logout").catch(console.error);
    set(user ? { user } : { user, setupDone: null });
  },
  setIsSetup: (isSetup) => set({ isSetup }),
  setTheme: (theme) => {
    storeTheme(theme);
    applyTheme(theme);
    set({ theme });
  },
}));
