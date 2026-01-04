cargo check 2>&1 | Out-File -FilePath check_output.txt
Get-Content check_output.txt
