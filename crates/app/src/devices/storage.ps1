# Metadata only. The GUI opens a read-only handle after explicit selection.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$geometry = @{}
Get-CimInstance Win32_DiskDrive -ErrorAction SilentlyContinue | ForEach-Object { $geometry[[int]$_.Index] = $_ }
$items = @(
    foreach ($disk in Get-Disk) {
        $number = [int]$disk.Number
        $info = $geometry[$number]
        $drive = @{
            name = "Disk $number"
            path = "\\.\PhysicalDrive$number"
            type = 'disk'
            model = [string]$disk.FriendlyName
            serial = [string]$disk.SerialNumber
            size = [uint64]$disk.Size
            'log-sec' = [uint64]$disk.LogicalSectorSize
            'phy-sec' = [uint64]$disk.PhysicalSectorSize
            ro = [bool]$disk.IsReadOnly
            tracks = $info.TotalTracks
            cylinders = $info.TotalCylinders
            'sectors-per-track' = $info.SectorsPerTrack
        }
        $drive
        foreach ($part in Get-Partition -DiskNumber $number -ErrorAction SilentlyContinue) {
            $row = $drive.Clone()
            $row.type = 'part'
            $row.pkname = $drive.name
            $row.name = "$number.$($part.PartitionNumber)"
            $row.size = [uint64]$part.Size
            $row.offset = [uint64]$part.Offset
            $row['container-size'] = $drive.size
            $row.ro = [bool]($drive.ro -or $part.IsReadOnly)
            $vol = Get-Volume -Partition $part -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($vol) {
                $row.fstype = [string]$vol.FileSystem
                $row.label = [string]$vol.FileSystemLabel
                $row.uuid = [string]$vol.UniqueId
                $row.cluster = [uint64]$vol.AllocationUnitSize
                if ($vol.DriveLetter) {
                    $row.mountpoint = "$($vol.DriveLetter):\"
                    $row.name = "$($row.name) · $($vol.DriveLetter):"
                }
            }
            $row
        }
    }
)
@{blockdevices = $items} | ConvertTo-Json -Depth 4 -Compress
