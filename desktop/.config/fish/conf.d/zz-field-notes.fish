# The light paper palette belongs only to Kitty; keep other terminals unchanged.
if set -q KITTY_WINDOW_ID
    set -g fish_color_normal 202e29
    set -g fish_color_command 234e68 --bold
    set -g fish_color_param 2a4037
    set -g fish_color_option 27533b
    set -g fish_color_keyword 713b59
    set -g fish_color_quote 285439
    set -g fish_color_operator 713b59
    set -g fish_color_redirection 713b59
    set -g fish_color_escape 913922
    set -g fish_color_end 7c450d
    set -g fish_color_comment 475950 --italics
    set -g fish_color_autosuggestion 57645c
    set -g fish_color_gray 57645c
    set -g fish_color_cwd 933b25 --bold
    set -g fish_color_user 215956
    set -g fish_color_host 264e70
    set -g fish_color_host_remote 285439
    set -g fish_color_selection 202e29 --background=c2d5c5
    set -g fish_color_search_match 202e29 --background=c2d5c5
    set -g fish_color_error 8e2326 --bold
    set -g fish_color_status 8e2326
    set -g fish_color_cancel 8e2326
    set -g fish_pager_color_completion 202e29
    set -g fish_pager_color_prefix 933b25 --bold
    set -g fish_pager_color_description 42584e
    set -g fish_pager_color_progress 42584e
    set -g fish_pager_color_selected_background --background=c2d5c5
end