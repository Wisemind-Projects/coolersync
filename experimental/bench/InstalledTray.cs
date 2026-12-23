// SPDX-License-Identifier: MPL-2.0
// Temporary handoff for the real USB benchmark. Register exactly one running
// app by PID and start time, never a file, driver or service. No forced exit.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

namespace CoolerSyncBench {
    public static class InstalledTray {
        [StructLayout(LayoutKind.Sequential)]
        struct UniqueProcess {
            public uint pid;
            public System.Runtime.InteropServices.ComTypes.FILETIME started;
        }
        [DllImport("rstrtmgr.dll", CharSet=CharSet.Unicode)]
        static extern int RmStartSession(out uint session, uint flags, StringBuilder key);
        [DllImport("rstrtmgr.dll", CharSet=CharSet.Unicode)]
        static extern int RmRegisterResources(uint session, uint files, IntPtr names,
            uint count, ref UniqueProcess process, uint services, IntPtr serviceNames);
        [DllImport("rstrtmgr.dll")]
        static extern int RmShutdown(uint session, uint flags, IntPtr callback);
        [DllImport("rstrtmgr.dll")]
        static extern int RmEndSession(uint session);

        static void Check(int result) {
            if(result!=0)throw new System.ComponentModel.Win32Exception(result);
        }
        public static void Close(Process process) {
            string expected=System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
                "CoolerSync","CoolerSync.exe");
            if(!String.Equals(process.MainModule.FileName,expected,StringComparison.OrdinalIgnoreCase)
                || process.SessionId!=Process.GetCurrentProcess().SessionId)
                throw new InvalidOperationException("Unexpected process.");
            var target=new UniqueProcess {pid=(uint)process.Id};
            long time=process.StartTime.ToFileTimeUtc();
            target.started.dwHighDateTime=(int)(time>>32);
            target.started.dwLowDateTime=(int)time;
            uint session;
            Check(RmStartSession(out session,0,new StringBuilder(33)));
            try {
                Check(RmRegisterResources(session,0,IntPtr.Zero,1,ref target,0,IntPtr.Zero));
                Check(RmShutdown(session,0,IntPtr.Zero));
                if(!process.WaitForExit(5000))throw new InvalidOperationException("CoolerSync did not exit.");
            } finally {RmEndSession(session);}
        }
    }
}
