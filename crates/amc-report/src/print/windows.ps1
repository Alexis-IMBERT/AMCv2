# Prints the images of some pages at their real size, or lists the printers.
# The choices come from a JSON file, so that nothing in them can be run.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
try {
    Add-Type -AssemblyName System.Drawing
    if (-not $env:AMCV2_PRINT_JOB) {
        $default = (New-Object System.Drawing.Printing.PrinterSettings).PrinterName
        foreach ($name in [System.Drawing.Printing.PrinterSettings]::InstalledPrinters) {
            if ($name -eq $default) { "*$name" } else { " $name" }
        }
        exit 0
    }
    $job = Get-Content -Raw -Encoding UTF8 -LiteralPath $env:AMCV2_PRINT_JOB | ConvertFrom-Json
    $document = New-Object System.Drawing.Printing.PrintDocument
    # No window with the progress.
    $document.PrintController = New-Object System.Drawing.Printing.StandardPrintController
    $document.DocumentName = $job.title
    $settings = $document.PrinterSettings
    if ($job.printer) { $settings.PrinterName = $job.printer }
    if (-not $settings.IsValid) { throw "this printer does not exist: $($settings.PrinterName)" }
    if ($job.file) {
        $settings.PrintToFile = $true
        $settings.PrintFileName = $job.file
    }
    if ($job.duplex) { $settings.Duplex = [System.Drawing.Printing.Duplex]$job.duplex }
    $pages = @($job.pages)
    $script:index = 0
    # Lengths are in hundredths of an inch.
    $document.add_QueryPageSettings({
        param($from, $e)
        $page = $pages[$script:index]
        $width = [Math]::Min($page.width, $page.height)
        $height = [Math]::Max($page.width, $page.height)
        $e.PageSettings.Landscape = $page.width -gt $page.height
        $paper = $null
        foreach ($size in $e.PageSettings.PrinterSettings.PaperSizes) {
            if ([Math]::Abs($size.Width - $width) -le 4 -and [Math]::Abs($size.Height - $height) -le 4) {
                $paper = $size
                break
            }
        }
        if ($paper) {
            $e.PageSettings.PaperSize = $paper
        } else {
            # A small page can be printed on a larger paper, not the opposite.
            $usual = $e.PageSettings.PaperSize
            if ($usual.Width + 4 -lt $width -or $usual.Height + 4 -lt $height) {
                throw "the printer has no paper of $([Math]::Round($width * 0.254)) x $([Math]::Round($height * 0.254)) mm"
            }
        }
    })
    $document.add_PrintPage({
        param($from, $e)
        $page = $pages[$script:index]
        $image = [System.Drawing.Image]::FromFile($page.image)
        try {
            # The origin is the corner of the area where the printer can write.
            $x = -$e.PageSettings.HardMarginX
            $y = -$e.PageSettings.HardMarginY
            $area = New-Object System.Drawing.RectangleF $x, $y, $page.width, $page.height
            $e.Graphics.DrawImage($image, $area)
        } finally {
            $image.Dispose()
        }
        $script:index += 1
        $e.HasMorePages = $script:index -lt $pages.Count
    })
    $document.Print()
    if ($script:index -ne $pages.Count) { throw "only $($script:index) pages were printed" }
} catch {
    [Console]::Error.WriteLine($_.Exception.GetBaseException().Message)
    exit 1
}
