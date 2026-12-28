import { InputHTMLAttributes, forwardRef, useId, useState } from "react";
import { cn } from "../../lib/cn";
import { Eye, EyeOff } from "lucide-react";

export interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  error?: string;
  label?: string;
  helperText?: string;
  icon?: React.ReactNode;
}

export const Input = forwardRef<HTMLInputElement, InputProps>(
  ({ className, error, label, helperText, icon, type, id, ...props }, ref) => {
    const autoId = useId();
    const inputId = id || autoId;
    const [showPassword, setShowPassword] = useState(false);
    const isPassword = type === "password";
    const inputType = isPassword ? (showPassword ? "text" : "password") : type;

    return (
      <div className="flex flex-col gap-1.5 w-full">
        {label && <label htmlFor={inputId} className="text-label text-ink-700 dark:text-ink-300 font-medium">{label}</label>}
        <div className="relative flex items-center w-full">
          {icon && <div className="absolute left-3 text-ink-500">{icon}</div>}
          <input
            id={inputId} ref={ref} type={inputType}
            className={cn("input", error && "input-error", icon ? "pl-10" : "pl-3", isPassword ? "pr-10" : "pr-3", className)}
            {...props}
          />
          {isPassword && (
            <button type="button" onClick={() => setShowPassword(!showPassword)} className="absolute right-3 text-ink-400 hover:text-ink-700 " aria-label={showPassword ? "Hide password" : "Show password"}>
              {showPassword ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
            </button>
          )}
        </div>
        {error && <p className="text-body-sm text-danger-500">{error}</p>}
        {helperText && !error && <p className="text-body-sm text-ink-500">{helperText}</p>}
      </div>
    );
  }
);
Input.displayName = "Input";
