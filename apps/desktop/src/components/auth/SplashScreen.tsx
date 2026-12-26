interface SplashScreenProps {
  message?: string;
}

export function SplashScreen({
  message = "Preparando tu aventura...",
}: SplashScreenProps) {
  return (
    <div className="relative flex h-screen w-screen flex-col items-center justify-center overflow-hidden bg-[#08090c] text-zinc-100 select-none">
      <div
        aria-hidden
        className="pointer-events-none absolute h-96 w-96 rounded-full bg-emerald-500/10 blur-[120px]"
      />

      <div className="noise-enter relative z-10 flex w-72 flex-col items-center gap-5">
        <img
          src="/favicon.ico"
          alt="Noise Launcher"
          className="h-24 w-24 rounded-2xl object-contain drop-shadow-[0_12px_30px_rgba(0,0,0,0.65)]"
        />

        <div className="text-center space-y-1">
          <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
            Noise Launcher
          </h1>
          <p className="text-xs font-semibold tracking-wider text-emerald-400 uppercase">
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
