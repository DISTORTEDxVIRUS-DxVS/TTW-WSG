# TTW WSG progress dashboard

This optional Windows dashboard watches the stdout log of a v2.8.0 command-line install with `--verify`. It does not launch the game or modify the installation. The Rust process sends a frame to the PowerShell window every five seconds.

## Build and run

Use PowerShell 7 on Windows with the stable Rust MSVC toolchain and Visual Studio C++ build tools. Run these commands from this directory in a developer shell.

~~~powershell
.\Build.cmd
.\Test-InstallState.ps1
.\Test-DashboardActions.ps1
~~~

For a running installation, pass the installer process ID and the absolute path of the file receiving its standard output. Use a new output file for each install. This example assumes the installation process is already available as `$setup` and the output path as `$stdout`.

~~~powershell
.\Watch-Install.ps1 -LogPath $stdout -Profile SALVO -InstallerId $setup.Id
~~~

Choose `WSG` for the original profile or `SALVO` when Setup was started with `--salvo`. Omit `-InstallerId` to check a finished log. The watcher creates a unique status file beside the log. Keep logs outside the repository. To check the tracker against a complete SALVO log, run `.\Test-InstallState.ps1 -ReplayLog $stdout`.

## Reading the display

The heading lists work in progress by archive. A worker finishing a check cannot hide another worker extracting a large package. Recent activity shows log messages. Progress counts distinct successful SHA-256 readbacks, including any successful recovery. The original profile checks 19 archives and SALVO checks 21. The bar can reach 100% before publication finishes. Wait for **Complete**.

**Keep open** suspends the 15-second completion countdown. **Open logs** opens the folder containing the run log. Closing the monitor leaves the installer running. To use a terminal display instead, set `$env:TTW_WSG_MONITOR = 'console'` in your PowerShell session.
