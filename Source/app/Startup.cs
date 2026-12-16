// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;

[assembly: AssemblyCompany("Wisemind Projects")]
[assembly: AssemblyTitle("CoolerSync")]
[assembly: AssemblyProduct("CoolerSync")]
[assembly: AssemblyDescription("CoolerSync")]
[assembly: AssemblyVersion("1.0.0.1")]
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

// Standard-user entry point for Windows Startup Apps. The installer owns the
// task, its fixed executable path and its arguments. No arguments are forwarded.
internal static class Startup {
    const string JobName = "CoolerSync - Dashboard (F377B481)";
    const string JobTag = "CoolerSync / F377B481-945D-4FBD-8C9E-3BFDC8399B9D";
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
            string app = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "CoolerSync.exe");
            // Upgrades keep the preview's installation directory and Windows startup entry.
            if (!String.Equals(app, Path.Combine(programFiles, "CoolerSync Preview", "CoolerSync.exe"), StringComparison.OrdinalIgnoreCase) &&
                !String.Equals(app, Path.Combine(programFiles, "CoolerSync", "CoolerSync.exe"), StringComparison.OrdinalIgnoreCase))
                return 3;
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
