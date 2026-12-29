interface SplashScreenProps {
  message?: string;
}

export function SplashScreen({
  message = "Preparando tu aventura...",
}: SplashScreenProps) {
  return (
    <div className="relative flex h-screen w-screen flex-col items-center justify-center overflow-hidden bg-[#08090c] text-zinc-100 select-none">
      <div className="noise-enter relative z-10 flex w-72 flex-col items-center gap-5">
        <img
          src="/favicon.ico"
          alt="Noise Launcher"
          className="noise-breathe h-24 w-24 rounded-2xl object-contain"
        />

        <div className="text-center space-y-1">
          <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
            Noise Launcher
          </h1>
          <p className="text-xs font-medium text-emerald-400">
            Webocraft: Returns
          </p>
        </div>

        <div className="w-full space-y-2.5">
          <div className="h-1 w-full overflow-hidden rounded-full bg-white/[0.08]">
            <div className="noise-indeterminate h-full w-1/2 origin-left rounded-full bg-emerald-400" />
          </div>
          <p className="text-center text-xs text-zinc-400">{message}</p>
        </div>
      </div>
    </div>
  );
}
