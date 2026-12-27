using System;
using System.Globalization;
using System.Text;
using System.Threading;

Console.InputEncoding = Encoding.UTF8;
Console.OutputEncoding = new UTF8Encoding(false);

static void Afficher(short mesure)
{
    Console.WriteLine(FormattableString.Invariant($"Mesure {mesure} · {mesure / 10.0:F1} °C"));
}

if (args is ["--background"])
{
    Console.WriteLine("Relevé de la station en arrière-plan");
    foreach (short mesure in new short[] { 214, 215, 217, 216, 218 })
    {
        Afficher(mesure);
        Thread.Sleep(1000);
    }
    Console.WriteLine("Cinq relevés terminés.");
    return;
}

Console.WriteLine("Saisissez une mesure en dixièmes de degré ou « fin ».");
while (Console.ReadLine() is string ligne && ligne != "fin")
{
    if (short.TryParse(ligne, NumberStyles.Integer, CultureInfo.InvariantCulture, out short mesure))
        Afficher(mesure);
    else
        Console.Error.WriteLine("Entier signé sur 16 bits attendu.");
}
Console.WriteLine("Session terminée.");
