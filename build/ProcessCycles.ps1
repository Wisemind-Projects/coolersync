# SPDX-License-Identifier: MPL-2.0
if (!('CoolerSyncBench.Cpu' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace CoolerSyncBench {
    public static class Cpu {
        [DllImport("kernel32.dll",SetLastError=true)]
        static extern bool QueryProcessCycleTime(IntPtr process,out ulong cycles);
        public static ulong Read(IntPtr process) {
            ulong n;
            if(!QueryProcessCycleTime(process,out n))throw new System.ComponentModel.Win32Exception();
            return n;
        }
    }
}
'@
}
