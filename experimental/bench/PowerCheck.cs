// SPDX-License-Identifier: MPL-2.0
using System;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Threading;

[assembly:DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
namespace CoolerSync {
    // This checks units over a similar observation window. It is not a timer.
    static class PowerCheck {
        static int Main() {
            const int count = 20;
            double sum = 0, maximum = 0;
            using (var power = new PowerCounter()) {
                power.Read();
                for (int i = 0; i < count; i++) {
                    Thread.Sleep(1050);
                    // Two PDH snapshots bracket the blocking WMI request.
                    power.Read();
                    if (!power.LastWasPdh) return Unavailable();
                    double? wmi = WindowsData.ReadPower();
                    double? pdh = power.Read();
                    if (!power.LastWasPdh || !pdh.HasValue || !wmi.HasValue) return Unavailable();
                    double delta = Math.Abs(wmi.Value - pdh.Value);
                    sum += delta;
                    maximum = Math.Max(maximum, delta);
                }
            }
            string fields = string.Format(CultureInfo.InvariantCulture,
                "\"pairs\":{0},\"meanAbsoluteWatts\":{1:F4},\"maxAbsoluteWatts\":{2:F4}",
                count, sum / count, maximum);
            Console.WriteLine("{" + fields + "}");
            return 0;
        }

        static int Unavailable() {
            Console.Error.WriteLine("Both PDH and WMI must report package 0 power for every pair.");
            return 1;
        }
    }
}
