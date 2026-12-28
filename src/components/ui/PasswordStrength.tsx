import { useMemo } from "react";
import { CheckCircle2 } from "lucide-react";

export function PasswordStrength({ password }: { password: string }) {
  const strength = useMemo(() => {
    if (!password) return 0;
    let score = 0;
    if (password.length >= 8) score++;
    if (password.length >= 12) score++;
    if (/[A-Z]/.test(password) && /[a-z]/.test(password)) score++;
    if (/[0-9]/.test(password)) score++;
    if (/[^A-Za-z0-9]/.test(password)) score++;
    return Math.min(score, 4);
  }, [password]);

  const getColor = () => {
    if (strength <= 1) return "bg-danger-500";
    if (strength === 2) return "bg-yellow-500";
    if (strength === 3) return "bg-blue-500";
    return "bg-success-500";
  };

  return (
    <div className="space-y-2 mt-2">
      <div className="flex gap-1 h-1.5 w-full">
        {[1, 2, 3, 4].map((level) => (
          <div 
            key={level} 
            className={`flex-1 rounded-full transition-all duration-300 ${strength >= level ? getColor() : "bg-ink-300/50"}`} 
          />
        ))}
      </div>
      <div className="flex justify-end items-center text-micro">
        {strength >= 3 && <span className="text-success-500 flex items-center gap-1 font-medium">Strong <CheckCircle2 className="w-3 h-3" /></span>}
        {strength === 2 && <span className="text-yellow-500 font-medium">Fair</span>}
        {strength <= 1 && password.length > 0 && <span className="text-danger-500 font-medium">Weak</span>}
      </div>
    </div>
  );
}
