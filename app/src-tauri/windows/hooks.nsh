; Дополнение к установщику Tauri. Вместе с «Доской» уходит то, что она сама записала в реестр: её имя в уведомлениях и как
; запустить её ради нажатой кнопки (src/toast.rs). При обновлении остаётся.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\io.github.primusfixer.doska"
    DeleteRegKey HKCU "Software\Classes\CLSID\{75d29b27-9ba8-442b-b32e-39ebfa8fa891}"
  ${EndIf}
!macroend
