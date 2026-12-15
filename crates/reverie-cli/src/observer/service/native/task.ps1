# Fixed program. All user paths are data, including spaces and quotes.
$ErrorActionPreference = 'Stop'
$name = 'Reverie-Observer-' + $env:REVERIE_JOB_ID
$arguments = 'service run ' + $env:REVERIE_JOB_ID
$operation = $env:REVERIE_JOB_OPERATION
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$service = New-Object -ComObject Schedule.Service
$service.Connect()
$folder = $service.GetFolder('\')
$task = $null
try {
    $task = $folder.GetTask($name)
} catch {
    if ($_.Exception.GetBaseException().HResult -ne -2147024894) { throw }
}

function IsCurrentUser([string] $user) {
    if ($user -eq $sid) { return $true }
    return ([Security.Principal.NTAccount]::new($user)).Translate([Security.Principal.SecurityIdentifier]).Value -eq $sid
}

if ($null -ne $task) {
    $def = $task.Definition
    if ($def.Actions.Count -ne 1 -or $def.Triggers.Count -ne 1) { exit 13 }
    $exec = $def.Actions.Item(1)
    $trigger = $def.Triggers.Item(1)
    if ($exec.Type -ne 0 -or $exec.Path -cne $env:REVERIE_JOB_EXE -or
        $exec.WorkingDirectory -cne $env:REVERIE_JOB_HOME -or $exec.Arguments -cne $arguments -or
        $def.Principal.LogonType -ne 3 -or $def.Principal.RunLevel -ne 0 -or
        !(IsCurrentUser $def.Principal.UserId) -or $trigger.Type -ne 9 -or
        !(IsCurrentUser $trigger.UserId) -or !$trigger.Enabled -or
        $def.Settings.RestartCount -ne 0 -or $def.Settings.WakeToRun -or
        $def.Settings.MultipleInstances -ne 2 -or $trigger.Repetition.Interval) { exit 13 }
} elseif ($operation -eq 'install') {
    $def = $service.NewTask(0)
    $def.RegistrationInfo.Description = 'Reverie observation for this login'
    $def.Principal.UserId = $sid
    $def.Principal.LogonType = 3
    $def.Principal.RunLevel = 0
    $trigger = $def.Triggers.Create(9)
    $trigger.UserId = $sid
    $exec = $def.Actions.Create(0)
    $exec.Path = $env:REVERIE_JOB_EXE
    $exec.Arguments = $arguments
    $exec.WorkingDirectory = $env:REVERIE_JOB_HOME
    $def.Settings.ExecutionTimeLimit = 'PT0S'
    $def.Settings.DisallowStartIfOnBatteries = $false
    $def.Settings.StopIfGoingOnBatteries = $false
    $def.Settings.MultipleInstances = 2
    $def.Settings.WakeToRun = $false
    # TASK_CREATE only. Never overwrite a racing registration.
    $task = $folder.RegisterTaskDefinition($name, $def, 2, $sid, $null, 3, $null)
} else {
    exit 10
}

if ($operation -eq 'status') {
    if ($task.Enabled) { exit 12 }
    exit 11
}
if ($operation -eq 'install') {
    $task.Enabled = $true
    $null = $task.Run($null)
    exit 12
}
$task.Enabled = $false
if ($task.State -eq 4 -or $task.State -eq 2) { $task.Stop(0) }
if ($operation -eq 'remove') {
    $folder.DeleteTask($name, 0)
    exit 10
}
exit 11
