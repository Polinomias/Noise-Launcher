import { cva, type VariantProps } from "class-variance-authority";
import type { HTMLAttributes } from "react";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1.5 rounded-md px-2.5 py-0.5 text-xs font-medium border",
  {
    variants: {
      variant: {
        default: "bg-zinc-800/80 text-zinc-300 border-zinc-700/80",
        success: "bg-emerald-500/10 text-emerald-400 border-emerald-500/25",
        warning: "bg-amber-500/10 text-amber-400 border-amber-500/25",
        danger: "bg-red-500/10 text-red-400 border-red-500/25",
        info: "bg-sky-500/10 text-sky-400 border-sky-500/25",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  },
);

export interface BadgeProps
  extends HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, variant, ...props }: BadgeProps) {
  return (
    <span className={cn(badgeVariants({ variant, className }))} {...props} />
  );
}
