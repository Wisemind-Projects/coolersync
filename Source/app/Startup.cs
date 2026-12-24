// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;

[assembly: AssemblyCompany("Wisemind Projects")]
#if RUST_EDITION
[assembly: AssemblyTitle("CoolerSync Rust")]
[assembly: AssemblyProduct("CoolerSync Rust")]
[assembly: AssemblyDescription("CoolerSync Rust")]
[assembly: AssemblyVersion("0.1.0.0")]
#else
[assembly: AssemblyTitle("CoolerSync")]
[assembly: AssemblyProduct("CoolerSync")]
[assembly: AssemblyDescription("CoolerSync")]
[assembly: AssemblyVersion("1.0.0.1")]
#endif
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

// Standard-user entry point for Windows Startup Apps. The installer owns the
// task, its fixed executable path and its arguments. No arguments are forwarded.
internal static class Startup {
#if RUST_EDITION
    const string JobName = "CoolerSync Rust - Dashboard (255CE7B1)";
    const string JobTag = "CoolerSync Rust / 255CE7B1-C901-4695-BB46-5D9CDA5ACAF4";
#else
    const string JobName = "CoolerSync - Dashboard (F377B481)";
    const string JobTag = "CoolerSync / F377B481-945D-4FBD-8C9E-3BFDC8399B9D";
#endif
    [STAThread]
    static int Main() {
        Thread.Sleep(TimeSpan.FromSeconds(15));
        try {
            dynamic service = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service", true));
            service.Connect();
            dynamic task = service.GetFolder(@"\").GetTask(JobName);
            dynamic definition = task.Definition;
            if (definition.RegistrationInfo.Description != JobTag ||
                definition.Triggers.Count != 0 || definition.Actions.Count != 1)
                return 2;
            dynamic action = definition.Actions[1];
            string programFiles = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
#if RUST_EDITION
            string folder = Path.Combine(programFiles, "CoolerSync Rust");
            string app = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "coolersync-rust.exe");
            string args = action.Arguments;
            if (!String.Equals(app, Path.Combine(folder, "coolersync-rust.exe"), StringComparison.OrdinalIgnoreCase) ||
                !String.Equals((string)action.WorkingDirectory, folder, StringComparison.OrdinalIgnoreCase) ||
                (args != "--tray" && args != "--send --tray"))
                return 3;
#else
            string app = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "CoolerSync.exe");
            // Upgrades keep the preview's installation directory and Windows startup entry.
            if (!String.Equals(app, Path.Combine(programFiles, "CoolerSync Preview", "CoolerSync.exe"), StringComparison.OrdinalIgnoreCase) &&
                !String.Equals(app, Path.Combine(programFiles, "CoolerSync", "CoolerSync.exe"), StringComparison.OrdinalIgnoreCase))
                return 3;
#endif
            if (!String.Equals((string)action.Path, app, StringComparison.OrdinalIgnoreCase) ||
                !File.Exists(app)) return 3;
            if (!task.Enabled) return 4;
            if (task.State != 4) task.Run(null);
            return 0;
        } catch (Exception ex) {
            return Marshal.GetHRForException(ex);
        }
    }
}
