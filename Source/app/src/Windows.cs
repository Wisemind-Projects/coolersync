// SPDX-License-Identifier: MPL-2.0
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Management;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
namespace CoolerSync {
public partial class WindowsData : IDisposable {
    [DllImport("kernel32.dll")]static extern bool GetSystemTimes(out ulong idle,out ulong kernel,out ulong user);
    [StructLayout(LayoutKind.Sequential)]class Memory {public uint length=64,load;public ulong total,avail,tp,ap,tv,av,ext;}
    [DllImport("kernel32.dll")]static extern bool GlobalMemoryStatusEx([In,Out] Memory m);
    ulong prevTotal,prevIdle;
    public static double? ConvertPower(string name,ulong? mw) {
        return name=="RAPL_Package0_PKG" && mw.HasValue && mw>0 && mw<=1000000?(double?)(mw.Value/1000.0):null;
    }
    public static double? ReadPower(){
        using(var query=new ManagementObjectSearcher(@"root\CIMV2","SELECT Name,Power FROM Win32_PerfFormattedData_PowerMeterCounter_EnergyMeter WHERE Name='RAPL_Package0_PKG'")){
            query.Options.Timeout=TimeSpan.FromSeconds(4);
            using(var result=query.Get())foreach(ManagementObject m in result)using(m){
                if(m["Power"]==null)return null;
                return ConvertPower((string)m["Name"],Convert.ToUInt64(m["Power"]));
            }
        }
        return null;
    }
    public Sample Sample(string fanKey){return Sample(new Preferences(),fanKey=="system"?1:0);}
    public Sample Sample(Preferences options,int channel){
        DateTime start=DateTime.UtcNow;double? power=null;
        try {power=ReadPower();}catch(Exception){power=null;}
        if((DateTime.UtcNow-start).TotalSeconds>5)power=null;
        var mem=new Memory();
        int? ram=GlobalMemoryStatusEx(mem)&&mem.load<=100?(int?)mem.load:null,cpu=null;
        ulong idle,kernel,user;
        if(GetSystemTimes(out idle,out kernel,out user)){
            ulong total=kernel+user;
            if(prevTotal!=0 && total>prevTotal && idle>=prevIdle && idle-prevIdle<=total-prevTotal)
                cpu=(int)Math.Round(100.0*(1-(double)(idle-prevIdle)/(total-prevTotal)));
            prevIdle=idle;prevTotal=total;
        }
        return NativeSample(start,cpu,ram,power,options,channel);
    }
}
}
