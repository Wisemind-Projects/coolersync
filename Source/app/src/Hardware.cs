// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace CoolerSync {
internal class Nvidia:IDisposable {
    [StructLayout(LayoutKind.Sequential)]struct Usage{public uint gpu,memory;}
    [DllImport("nvml.dll",CallingConvention=CallingConvention.Cdecl)]static extern int nvmlInit_v2();
    [DllImport("nvml.dll",CallingConvention=CallingConvention.Cdecl)]static extern int nvmlDeviceGetHandleByIndex_v2(uint i,out IntPtr handle);
    [DllImport("nvml.dll",CallingConvention=CallingConvention.Cdecl)]static extern int nvmlDeviceGetName(IntPtr h,StringBuilder name,uint length);
    [DllImport("nvml.dll",CallingConvention=CallingConvention.Cdecl)]static extern int nvmlDeviceGetTemperature(IntPtr h,int type,out uint temperature);
    [DllImport("nvml.dll",CallingConvention=CallingConvention.Cdecl)]static extern int nvmlDeviceGetUtilizationRates(IntPtr h,out Usage usage);
    [DllImport("nvml.dll",CallingConvention=CallingConvention.Cdecl)]static extern int nvmlShutdown();
    [DllImport("nvml.dll",CallingConvention=CallingConvention.Cdecl)]static extern int nvmlDeviceGetCount_v2(out uint count);
    bool started;
    internal void Read(Inventory inv){
        if(!started){if(nvmlInit_v2()!=0)throw new IOException("NVML unavailable.");started=true;}
        uint count;
        if(nvmlDeviceGetCount_v2(out count)!=0)throw new IOException("NVIDIA GPU unavailable.");
        for(uint i=0;i<count;i++){
            IntPtr handle;
            var name=new StringBuilder(128);
            if(nvmlDeviceGetHandleByIndex_v2(i,out handle)!=0 || nvmlDeviceGetName(handle,name,128)!=0)continue;
            string device="nvml/"+i.ToString(System.Globalization.CultureInfo.InvariantCulture);
            uint temp;Usage u;
            if(nvmlDeviceGetTemperature(handle,0,out temp)==0&&temp>0&&temp<=125)
                inv.Add("gpu",device+"/temperature","GPU Core",temp,device,name.ToString());
            if(nvmlDeviceGetUtilizationRates(handle,out u)==0&&u.gpu<=100)
                inv.Add("load",device+"/load","GPU Core",u.gpu,device,name.ToString());
        }
    }
    public void Dispose(){if(started)nvmlShutdown();started=false;}
}
}
