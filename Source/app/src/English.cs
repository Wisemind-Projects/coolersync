// SPDX-License-Identifier: MPL-2.0
using System;
using System.ComponentModel;
using System.Globalization;
using System.Threading;
namespace CoolerSync {
internal static class English {
    internal static void Use(){
        var culture=CultureInfo.GetCultureInfo("en-US");
        CultureInfo.DefaultThreadCurrentCulture=culture;
        CultureInfo.DefaultThreadCurrentUICulture=culture;
        Thread.CurrentThread.CurrentCulture=culture;
        Thread.CurrentThread.CurrentUICulture=culture;
    }
    internal static string Message(Exception e){
        var w=e as Win32Exception;
        if(w!=null){
            switch(w.NativeErrorCode){
                case 2: case 3: return "Device or driver not found.";
                case 5:return "Access denied. Run the app as administrator.";
                case 32:return "Another application is using the device.";
                case 1167:return "Device disconnected.";
                default:return "Device access failed (Windows error "+w.NativeErrorCode+").";
            }
        }
        if(e is DllNotFoundException || e is EntryPointNotFoundException)return "A required driver library is missing or incompatible.";
        if(e is UnauthorizedAccessException)return "Access denied. Check your administrator permissions.";
        if(e is System.Management.ManagementException)return "Windows could not read the hardware information.";
        return e.Message;
    }
}
}
